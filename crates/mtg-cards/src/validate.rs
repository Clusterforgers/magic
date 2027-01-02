//! Validation of rules data: the structure of a file by itself, and a file against the imported card.
//!
//! Every problem carries the path of the value it is about, in the form serde uses for parse errors
//! (`faces[0].abilities[1].Triggered.effects[2].If.then[0]`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use mtg_core::card::Subtype;

use crate::ability::{Ability, Limit, LoyaltyCost, Timing};
use crate::assemble::{MANA_WAYS, PLAIN_MANA_ABILITY, mana_shape, plain_mana_ability};
use crate::binds::{Binds, Objects, binds};
use crate::card::{Card, Face, ImplStatus, TokenSpec};
use crate::cost::{Cost, CostItem};
use crate::effect::{
    Destination, DieRow, Effect, Mode, NewTargets, Order, Place, Produce, TokenRef, ValueKind,
    VoteFor,
};
use crate::keyword::Keyword;
use crate::modify::{CastPermission, Duration, GameRule, Modification, Prohibited};
use crate::refs::{
    AbilityKind, Bounds, Pred, Ref, Selector, TargetSet, TargetSpec, Targetable, ZoneKind,
};
use crate::spend::{SpendOn, WhenSpent};
use crate::support::{PrintedCard, PrintedFace, oracle_fingerprint};
use crate::trigger::{EntersChoice, ReplaceBy, ReplaceWhen, ShieldShape, Step, TriggerPattern};
use crate::value::CastWay;
use crate::value::{Amount, Condition, CounterKind, StatKind, TurnTally};

/// One problem found in a file: where, and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The path inside the file; empty for the file as a whole.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

/// How deep the abilities of a token may make tokens whose abilities are counted.
const MOST_NESTED: u32 = 4;

/// Only a continuous effect follows a counter on the objects it names.
const COUNTER_DURATION_ONLY: &str =
    "only a continuous effect lasts for as long as the permanents it names have a counter";

/// Only a continuous effect ends when its controller pays to end it.
/// Only a rule about one player lasts until that player's next turn.
const R5514_THEIR_TURN_ONE_PLAYER: &str = "only a rule that a player has protection or that their life total can't change lasts until that player's next turn";

const E15G_PAID_ONLY: &str = "only a continuous effect lasts until its controller pays to end it";

/// An exchange of control names its two permanents with one reference or two.
const W6E_EXCHANGE_PAIR: &str =
    "an exchange of control names its two permanents with one reference or two";

/// A copy of a spell or a token copy has no ability of its own to keep.
const THIS_ABILITY_BECOMES_ONLY: &str =
    "only a permanent that becomes a copy keeps its own ability as an exception";

/// Only the rule that a permanent doesn't untap lasts through the next untap step of its controller.
const C7_UNTAP_ONLY: &str =
    "only a permanent that doesn't untap waits for its controller's next untap step";

/// Only a continuous effect waits for the next turn of the controller of what it changes.
const L294_TURN_ONLY: &str = "only a continuous effect applies during its controller's next turn";
/// The problem of `Duration::Clread17UntilExilesAnother` on anything but a permission.
const CLREAD17_PLAY_ONLY: &str =
    "only the permission to cast or play named cards ends with the next card exiled";
/// `UntilItsControllersNextCombatEnds` lasts only for a requirement that a creature attacks.
const R5502_COMBAT_ONLY: &str =
    "only a rule that a creature attacks lasts until its controller's next combat phase ends";

/// Only a rule follows a card on top of a library.
const R611_RULE_ONLY: &str = "only a rule lasts while a card stays on top of its library";

const SKIP_ONLY: &str = "only the rule that a player skips a turn lasts until the turn is skipped";

/// Only the rule that a player skips a step or combat lasts until it is skipped.
const RMT3_SKIP_ONLY: &str =
    "only the rule that a player skips a step or combat lasts until it is skipped";

/// Only a continuous effect lasts until a card is cast from exile.
const E17A_CAST_ONLY: &str = "only a continuous effect lasts until this card is cast from exile";

/// "As long as this isn't on the battlefield": the one condition a defining static may hold, since the engine applies a
/// defining ability off the battlefield without reading it and on the battlefield only while it holds (Grist, the Hunger
/// Tide).
fn not_on_battlefield(condition: &Condition) -> bool {
    matches!(
        condition,
        Condition::Compare { left: Amount::Count(selector), op: crate::value::Cmp::Eq, right: Amount::Fixed(0) }
            if selector.0 == [Pred::Is(Ref::This), Pred::In(ZoneKind::Battlefield)]
    )
}

/// The name of an enum value as serde writes it (`DealDamage`), for naming primitives.
/// Whether the replacement prevents only part of the damage, or only the next of it.
fn prevents_in_part(by: &ReplaceBy) -> bool {
    matches!(
        by,
        ReplaceBy::PreventUpTo(_)
            | ReplaceBy::PreventAmount(_)
            | ReplaceBy::R615PreventOfEachSource(_)
            | ReplaceBy::R110MayPreventAmount(_)
            | ReplaceBy::PreventAtMost(_)
            | ReplaceBy::PreventCounted(_)
            | ReplaceBy::R121PreventCountedNext(_)
            | ReplaceBy::PreventCountedAnd { .. }
            | ReplaceBy::PreventHalf
            | ReplaceBy::PreventAllBut(_)
            | ReplaceBy::PreventByCounters(_)
            | ReplaceBy::PreventHalfNext
            | ReplaceBy::PreventAllButNext(_)
            | ReplaceBy::PreventNext
            | ReplaceBy::PreventNextAnd(_)
    )
}

fn tag_of<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        Ok(serde_json::Value::Object(map)) if map.len() == 1 => {
            map.keys().next().cloned().unwrap_or_default()
        }
        _ => String::from("?"),
    }
}

/// The name of a part of a cost that takes all of a kind the payer has, with nothing to choose: "discard your hand"
/// (`Cost.Discard.Hand`), "reveal your hand" (`Cost.RevealFromHand.Hand`), "sacrifice all permanents you control"
/// (`Cost.Sacrifice.All`).
fn r303c_whole(item: &CostItem) -> Option<&'static str> {
    match item {
        CostItem::Discard {
            count: Amount::Count(counted),
            filter: None,
        } if counted.0 == [Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)] => {
            Some("Discard.Hand")
        }
        CostItem::RevealFromHand {
            count: Amount::Count(counted),
            filter,
        } if filter.is_empty()
            && counted.0 == [Pred::In(ZoneKind::Hand), Pred::OwnedBy(Ref::You)] =>
        {
            Some("RevealFromHand.Hand")
        }
        CostItem::Sacrifice {
            filter,
            count: Amount::Count(counted),
        } if counted.0.split_last()
            == Some((&Pred::ControlledBy(Ref::You), filter.0.as_slice())) =>
        {
            Some("Sacrifice.All")
        }
        _ => None,
    }
}

/// Whether the part of a cost that counts holds a fixed number or the X announced: the engine pays no other amount
/// (`Cost.PayLife.Counted`).
fn is_fixed(item: &CostItem) -> bool {
    let fixed = |amount: &Amount| {
        matches!(amount, Amount::Fixed(number) if *number >= 0) || *amount == Amount::X
    };
    match item {
        CostItem::PayLife(amount)
        | CostItem::PayEnergy(amount)
        | CostItem::Mill(amount)
        | CostItem::Draw(amount)
        | CostItem::DiscardRandom(amount)
        | CostItem::DamageToYou(amount)
        | CostItem::ExileTop(amount)
        | CostItem::Blight(amount) => fixed(amount),
        CostItem::RemoveCountersAmong { count, .. }
        | CostItem::PutCounters { count, .. }
        | CostItem::SpendCounters { count, .. }
        | CostItem::UntapPermanents { count, .. }
        | CostItem::RemoveCounters { count, .. }
        | CostItem::Sacrifice { count, .. }
        | CostItem::Discard { count, .. }
        | CostItem::TapPermanents { count, .. }
        | CostItem::ExileFromGraveyard { count, .. }
        | CostItem::ExileFromHand { count, .. }
        | CostItem::RevealFromHand { count, .. }
        | CostItem::ReturnToHand { count, .. }
        | CostItem::ExilePermanents { count, .. }
        | CostItem::Behold { count, .. }
        | CostItem::ExiledToGraveyard { count, .. }
        | CostItem::ToLibrary { count, .. } => fixed(count),
        _ => true,
    }
}

/// Whether an amount is one fixed number or another by a condition ("two cards if you're the monarch, one otherwise"),
/// which reads the same whoever pays.
fn r5g_fixed_by_condition(amount: &Amount) -> bool {
    match amount {
        Amount::When {
            then, otherwise, ..
        } => [then, otherwise]
            .iter()
            .all(|branch| matches!(***branch, Amount::Fixed(number) if number >= 0)),
        _ => false,
    }
}

/// Whether the amount of a part of a cost is the X announced.
fn amount_is_x(item: &CostItem) -> bool {
    match item {
        CostItem::PayLife(amount)
        | CostItem::PayEnergy(amount)
        | CostItem::Mill(amount)
        | CostItem::Draw(amount)
        | CostItem::DiscardRandom(amount)
        | CostItem::DamageToYou(amount)
        | CostItem::ExileTop(amount)
        | CostItem::Blight(amount) => *amount == Amount::X,
        CostItem::RemoveCountersAmong { count, .. }
        | CostItem::PutCounters { count, .. }
        | CostItem::SpendCounters { count, .. }
        | CostItem::UntapPermanents { count, .. }
        | CostItem::RemoveCounters { count, .. }
        | CostItem::Sacrifice { count, .. }
        | CostItem::Discard { count, .. }
        | CostItem::TapPermanents { count, .. }
        | CostItem::ExileFromGraveyard { count, .. }
        | CostItem::ExileFromHand { count, .. }
        | CostItem::RevealFromHand { count, .. }
        | CostItem::ReturnToHand { count, .. }
        | CostItem::ExilePermanents { count, .. }
        | CostItem::Behold { count, .. }
        | CostItem::ExiledToGraveyard { count, .. }
        | CostItem::ToLibrary { count, .. } => *count == Amount::X,
        _ => false,
    }
}

/// Whether text is a UUID in the lowercase 8-4-4-4-12 form Scryfall uses.
fn is_uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(group, len)| {
            group.len() == len && group.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
        })
}

/// The most an amount can be when it is fixed or a choice between fixed amounts; any other amount is left to the engine, which clamps it.
fn most_of(amount: &Amount) -> Option<i64> {
    match amount {
        Amount::Fixed(n) => Some(i64::from(*n)),
        Amount::When {
            then, otherwise, ..
        } => Some(most_of(then)?.max(most_of(otherwise)?)),
        _ => None,
    }
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// What a reference can be or must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Player,
    Object,
    /// A value an `Effect::ChooseValue` remembers.
    Value,
    Either,
}

impl Kind {
    const fn word(self) -> &'static str {
        match self {
            Kind::Value => "a chosen value",
            Kind::Player => "a player",
            Kind::Object => "an object",
            Kind::Either => "a player or an object",
        }
    }

    /// The kind of thing a reference is asked for, as the events count them.
    const fn asked(self) -> Option<bool> {
        match self {
            Kind::Player => Some(true),
            Kind::Object => Some(false),
            Kind::Value | Kind::Either => None,
        }
    }

    fn fits(self, want: Kind) -> bool {
        self == Kind::Either || want == Kind::Either || self == want
    }
}

fn kind_of_targetable(what: &Targetable) -> Kind {
    match what {
        Targetable::Player
        | Targetable::Opponent
        | Targetable::PlayerAmong(_)
        | Targetable::Clread23AsChosen(_) => Kind::Player,
        Targetable::Object(_) | Targetable::PerPlayer { .. } => Kind::Object,
        Targetable::Together { what, .. }
        | Targetable::Another { what, .. }
        | Targetable::ChosenBy { what, .. }
        | Targetable::R112OpponentChooses(what)
        | Targetable::AtRandom(what) => kind_of_targetable(what),
        Targetable::AnyTarget | Targetable::Either(_) => Kind::Either,
    }
}

/// Whether a token's card alone decides the predicate: a type, subtype, supertype or colour, or the negation of one.
fn w9c_token_pred(pred: &Pred) -> bool {
    match pred {
        Pred::Type(_) | Pred::Subtype(_) | Pred::Supertype(_) | Pred::Color(_) => true,
        Pred::Not(inner) => w9c_token_pred(inner),
        Pred::AnyOf(any) | Pred::R117AllOf(any) => any.iter().all(w9c_token_pred),
        _ => false,
    }
}

/// Whether a `Pay` step's cost is life alone ("unless they pay 3 life", "any other player may pay 2 life").
fn r6007_life_only(pay: &serde_json::Value) -> bool {
    pay.get("cost")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| {
            !items.is_empty() && items.iter().all(|item| item.get("PayLife").is_some())
        })
}

/// The shapes of steps the engine cannot run in the middle of an event, at any depth, named as the primitive each one
/// is (`ReplaceBy.Instead.<shape>`): modes chosen as a spell is put on the stack (`Modal`), a step that waits for its
/// own events to be applied (`Amass`, `Incubate`, a flip or clash until a loss: `Waits`), a spell cast (`Casts`) and a
/// payment (`Pays`). A question ("may", a choice of one way, a pick) is asked as the replacement applies.
fn w5d_skipped(effects: &[Effect]) -> BTreeSet<&'static str> {
    fn walk(value: &serde_json::Value, found: &mut BTreeSet<&'static str>) {
        match value {
            serde_json::Value::Object(fields) => {
                for (key, inner) in fields {
                    // A reflexive trigger's steps run later, on the stack, not in the middle of the event.
                    if key == "Reflexive" {
                        continue;
                    }
                    let until = inner.get("until") == Some(&serde_json::Value::Bool(true));
                    let shape = match key.as_str() {
                        "Modal" => Some("Instead.Modal"),
                        "Amass" | "Incubate" | "Empower" => Some("Instead.Waits"),
                        "FlipCoin" | "Clash" if until => Some("Instead.Waits"),
                        "CastFromZone" => Some("Instead.Casts"),
                        // A payment of life alone asks a yes or no, which the replacement asks as it applies.
                        "Pay" if r6007_life_only(inner) => Some("Instead.PaysLife"),
                        "Pay" => Some("Instead.Pays"),
                        _ => None,
                    };
                    found.extend(shape);
                    walk(inner, found);
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    let mut found = BTreeSet::new();
    if let Ok(value) = serde_json::to_value(effects) {
        walk(&value, &mut found);
    }
    found
}

/// The target specifications and bound names an ability body can see.
#[derive(Default, Clone)]
// Each flag is a separate place a reference may stand in.
#[allow(clippy::struct_excessive_bools)]
struct Scope {
    targets: Vec<(Kind, bool, bool)>,
    used: BTreeSet<usize>,
    in_trigger: bool,
    /// The changes of a static ability are being checked: `Affected` names the object each one applies to.
    in_static: bool,
    /// The count of counters an entering permanent gets: `Affected` is the entering card.
    r5511_entering: bool,
    /// How many `Pred::Test` are being checked around this point: `Candidate` names the object the innermost judges.
    tests: u8,
    /// `Dealer` names something: a triggered ability, or a replacement of damage.
    dealer: bool,
    names: Vec<BTreeMap<String, Kind>>,
    /// The names a `Let` fixed, which `Amount::Bound` may read.
    numbers: BTreeSet<String>,
    /// The names steps bound as what they moved, discarded, chose or found: visible to every later step, since a step that did not run took nothing and reads empty.
    moved: BTreeMap<String, Kind>,
}

impl Scope {
    fn new(targets: &[TargetSpec], in_trigger: bool) -> Scope {
        Scope {
            targets: targets
                .iter()
                .map(|spec| {
                    (
                        kind_of_targetable(&spec.what),
                        spec.divide.is_some(),
                        !spec.bounds.is_one(),
                    )
                })
                .collect(),
            used: BTreeSet::new(),
            in_trigger,
            dealer: in_trigger,
            in_static: false,
            r5511_entering: false,
            tests: 0,
            names: vec![BTreeMap::new()],
            numbers: BTreeSet::new(),
            moved: BTreeMap::new(),
        }
    }

    fn lookup(&self, name: &str) -> Option<Kind> {
        self.in_scope(name)
            .or_else(|| self.moved.get(name).copied())
    }

    /// The kind of a name bound in a scope that is still open.
    fn in_scope(&self, name: &str) -> Option<Kind> {
        self.names
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }
}

/// Where a walk stands in an effect list, which says whether "if you do" has an effect to ask about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    /// The first effect of a list, or no effect list.
    Nothing,
    /// An effect that has another before it.
    Effect,
    /// The condition of an `If` that has an effect before it.
    Condition,
}

/// What the amount being walked is the amount of.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Amounting {
    /// Anything but damage or counters.
    #[default]
    Other,
    /// Damage or counters, whose recipients each read their share of a division.
    Shared,
}

impl Amounting {
    fn of(shared: bool) -> Self {
        if shared { Self::Shared } else { Self::Other }
    }
}

// One flag for each fact about the card the walk checks a node against.
#[allow(clippy::struct_excessive_bools)]
struct Walker<'a> {
    tokens: &'a BTreeSet<String>,
    problems: Vec<Problem>,
    /// What the event of the trigger under the walk binds, one for each event it waits for; none where it is not known.
    event: Option<Vec<Binds>>,
    /// References that name nothing, or two things at once, for an event the trigger waits for.
    misbound: BTreeSet<String>,
    /// A step that takes a player or an object names the player a trigger's event is about.
    names_player: bool,
    uses: BTreeSet<String>,
    path: Vec<String>,
    scope: Scope,
    has_kicker: bool,
    /// The card may be cast for a cost of its own named `Alternative`: what `CastWith` that way asks for. A `FreeCast`
    /// with a cost is another way.
    czh_has_alternative: bool,
    /// The effects under the walk are those of a trigger on the source leaving the battlefield: nothing is attached by then.
    mp5_left: bool,
    /// The card has a Devour keyword: what `Amount::Devoured` reads.
    w7e_has_devour: bool,
    /// The costs of the card's Kicker keywords: what `KickedWith` may name.
    kickers: Vec<Cost>,
    /// Whether the card prints an optional additional cost ("As an additional cost to cast this spell, you may ...").
    has_additional_cost: bool,
    /// Whether the cost being walked takes objects the effects can name (`Ref::Paid`): a part that picks, or a required additional cost that does.
    pays_objects: bool,
    /// The cost under the walk is that of an activated ability, whose counted amounts the engine counts as it is announced.
    activated_cost: bool,
    /// The ability under the walk is an activated one whose cost removes counters from its source: the kinds `RemovedThisWay` reads.
    ep29_removes: Vec<crate::value::CounterKind>,
    /// The cost under the walk is paid rather than a mana cost, whose counted amounts the engine counts for the card cast.
    rather_cost: bool,
    /// Whether a required additional cost of the card counts the X the caster announces, which the effects read.
    counts_x: bool,
    x_free: bool,
    /// Whether a madness, foretell or freerunning cost of the face holds an `{X}`, which its spell reads.
    r283_keyword_x: bool,
    /// The alternative cost being walked is a keyword's (`AltCast`), whose `{X}` the cast announces.
    r301_alt_x: bool,
    /// Whether an `X` read here is the one announced for the ability being walked, which its effects read as it resolves.
    x_now: bool,
    /// Whether the walk is in an alternative cost of a spell, whose parts read the X the caster announces.
    r379_alt_x: bool,
    /// Walking the cost of a way whose least X the announcement reads (`ways::r115_way_least_x`): "X can't be 0" there.
    r115_least_way: bool,
    /// Whether a choice between costs is walked as the required additional cost of a spell, the one place the engine asks it.
    choosing: bool,
    /// Whether the cost walked is what a spell's caster pays in place of its mana cost, which pays all of a kind with
    /// nothing to choose ("reveal your hand").
    r400_alternative: bool,
    /// Whether a choice between costs is the whole cost of a payment an effect asks once ("unless they sacrifice a creature or
    /// pay 3 life"), which the engine asks of the payer.
    r281_paying: bool,
    /// A cost paid as an effect resolves (`Effect::Pay`, echo): a `GenericOf` part is counted then.
    r5511_resolving_cost: bool,
    /// Whether the cost walked is the cost of a payment an effect asks (`Effect::Pay`), the one place an `XAtMost` is read.
    r306_paying: bool,
    /// Walking a required additional cost of the card, which caps the X its spell announces (Open the Way).
    r5523_spell_cap: bool,
    /// What the amount being walked is the amount of, which says whether a divided amount has recipients to read it.
    amounting: Amounting,
    /// How many abilities deep the walk stands inside abilities that other abilities grant or tokens carry.
    nested: u32,
    /// Whether the ability walked is one of a token an effect describes, which `Ref::CleMaker` reads.
    cle_in_token: bool,
    /// The walk stands in the changes of a resolved effect (`Effect::Continuous`), whose granted static ability may grant
    /// abilities in turn (`Grant::R6701Nested` in the engine).
    r6701_effect_grant: bool,
    /// The walk stands in the exceptions of an entering copy, whose granted static ability is acquired by a copy effect and
    /// so may define characteristics (CR 604.3a).
    r121_copy_grant: bool,
    /// How many abilities deep an object has its own abilities: those of its card, of the effect that made it as a token and
    /// of the copy effect it entered by (CR 604.3a), which define its characteristics.
    own_depth: u32,
    /// The walk stands in the changes of a static ability that names spells, which may give a way to cast them
    /// (`Ability::AltCast`).
    r6701_spell_grant: bool,
    /// The values chosen before an emblem is made, which its abilities may read: the engine writes them in as the
    /// emblem is made.
    r4702_emblem_values: BTreeSet<String>,
    /// The object names bound around an ability an effect grants, which its `SameCard` may name: the engine fixes them as
    /// the grant begins (CR 611.2c).
    r6112_granted_outer: Option<Scope>,
    /// Where the walk stands in an effect list, for "if you do".
    after: After,
    /// The effect before the one being walked is a `May`, whose acceptance "if you do" asks about.
    after_may: bool,
    face: usize,
    /// The face has an `{X}` in a cycling cost or in the cost of a monstrosity, which its trigger on that action reads.
    w6c_cost_x: bool,
    spell_targets: Vec<TargetSpec>,
    x_uses: Vec<(usize, String)>,
    names: Vec<(usize, String, String)>,
    /// The names of the tokens the card defines itself, which its `Named` atoms may name ("a token named Wood").
    rmt7_token_names: BTreeSet<String>,
    /// The keywords the abilities grant: `AddKeyword`, the abilities of a token, the abilities a backup gives.
    granted: Vec<Keyword>,
}

impl<'a> Walker<'a> {
    fn new(tokens: &'a BTreeSet<String>) -> Self {
        Walker {
            tokens,
            problems: Vec::new(),
            event: None,
            misbound: BTreeSet::new(),
            names_player: false,
            uses: BTreeSet::new(),
            path: Vec::new(),
            scope: Scope::default(),
            has_kicker: false,
            czh_has_alternative: false,
            mp5_left: false,
            w7e_has_devour: false,
            kickers: Vec::new(),
            has_additional_cost: false,
            pays_objects: false,
            activated_cost: false,
            ep29_removes: Vec::new(),
            rather_cost: false,
            counts_x: false,
            x_free: false,
            r283_keyword_x: false,
            r301_alt_x: false,
            x_now: false,
            r379_alt_x: false,
            r115_least_way: false,
            choosing: false,
            r400_alternative: false,
            r281_paying: false,
            r5511_resolving_cost: false,
            r306_paying: false,
            r5523_spell_cap: false,
            amounting: Amounting::Other,
            nested: 0,
            cle_in_token: false,
            r6701_effect_grant: false,
            r121_copy_grant: false,
            own_depth: 0,
            r6701_spell_grant: false,
            r4702_emblem_values: BTreeSet::new(),
            r6112_granted_outer: None,
            after: After::Nothing,
            after_may: false,
            face: 0,
            w6c_cost_x: false,
            spell_targets: Vec::new(),
            x_uses: Vec::new(),
            names: Vec::new(),
            rmt7_token_names: BTreeSet::new(),
            granted: Vec::new(),
        }
    }

    fn at<T>(&mut self, segment: impl Into<String>, f: impl FnOnce(&mut Self) -> T) -> T {
        self.path.push(segment.into());
        let result = f(self);
        self.path.pop();
        result
    }

    /// The path as serde writes it: names joined by dots, indices attached (`effects[2].If.then[0]`).
    fn current_path(&self) -> String {
        let mut path = String::new();
        for segment in &self.path {
            if !path.is_empty() && !segment.starts_with('[') {
                path.push('.');
            }
            path.push_str(segment);
        }
        path
    }

    fn problem(&mut self, message: impl Into<String>) {
        self.problems.push(Problem {
            path: self.current_path(),
            message: message.into(),
        });
    }

    /// Holds a reference to the event of a trigger against what each event it waits for binds.
    fn names_event(&mut self, r: &Ref, want: Kind) {
        // "That spell or ability": the doer is asked for beside the spell, and there is none when a spell was cast.
        let either = *r == Ref::Dealer && self.event.iter().flatten().any(|event| event.ability);
        if either {
            return;
        }
        // Damage goes to a player or an object: the words of the card say which.
        self.names_player |= want == Kind::Either
            && *r == Ref::Triggering
            && self.event.as_ref().is_some_and(|events| {
                (events.iter()).any(|event| event.player && event.objects == Objects::Nothing)
            });
        let faults: Vec<String> = (self.event.iter().flatten())
            .filter_map(|event| event.fault(r, want.asked()))
            .map(|fault| format!("{}: {fault}", tag_of(r)))
            .collect();
        self.misbound.extend(faults);
    }

    /// The price that calls a delayed trigger off: mana without {X}, paid by a player.
    fn unless_paid(&mut self, price: Option<&crate::effect::UnlessPaid>) {
        let Some(price) = price else {
            return;
        };
        self.uses("DelayedTrigger", "unless_paid");
        self.at("unless_paid", |w| {
            w.at("who", |w| w.reference(&price.who, Kind::Player));
            if price.cost.has_x() {
                w.problem("the price that calls a delayed trigger off has no {X}");
            }
        });
    }

    /// Enters a delayed trigger, which names the objects its creating ability called so when its own event is about none
    /// (CR 603.7c); returns the event around it.
    fn delayed_event(&mut self, when: &TriggerPattern) -> Option<Vec<Binds>> {
        let outer = self.event.take();
        self.event = outer
            .as_ref()
            .map(|around| crate::binds::carried(&binds(when), around));
        outer
    }

    fn uses(&mut self, group: &str, tag: &str) {
        self.uses.insert(format!("{group}.{tag}"));
    }

    fn expect(&mut self, found: Kind, want: Kind) {
        if !found.fits(want) {
            self.problem(format!(
                "expected {} but this is {}",
                want.word(),
                found.word()
            ));
        }
    }

    /// A name read as a chosen value must be bound by an earlier `ChooseValue`.
    fn chosen_as(&mut self, name: &str) {
        match self.scope.lookup(name) {
            Some(Kind::Value) => {}
            Some(_) => self.problem(format!("`{name}` is not a chosen value")),
            None if self.r4702_emblem_values.contains(name) => {}
            None => self.problem(format!("`{name}` is not bound by an earlier step")),
        }
    }

    /// What a `ChooseValue` asks for: the amounts of a number and the selector of a name are read in the scope so far.
    fn value_kind(&mut self, kind: &ValueKind) {
        match kind {
            ValueKind::CardName(selector) => self.at("kind", |w| w.selector(selector)),
            ValueKind::Number(min, max) => {
                if let (Amount::Fixed(low), Amount::Fixed(high)) = (min, max)
                    && low > high
                {
                    self.problem(format!("the minimum {low} is above the maximum {high}"));
                }
                self.at("min", |w| w.amount(min));
                self.at("max", |w| w.amount(max));
            }
            ValueKind::Options(words) if words.len() < 2 => {
                self.problem("a choice of words needs at least two");
            }
            ValueKind::OptionsNotNoted(words) => {
                self.uses("ValueKind", "OptionsNotNoted");
                if words.len() < 2 {
                    self.problem("a choice of words needs at least two");
                }
            }
            ValueKind::CardTypeOf(kinds) if kinds.len() < 2 => {
                self.problem("a choice of card types needs at least two");
            }
            ValueKind::CreatureTypeExcept(left_out) if left_out.is_empty() => {
                self.problem("a creature type other than none is any creature type");
            }
            ValueKind::R113CreatureTypeOfNotNoted(of) => {
                self.uses("ValueKind", "R113CreatureTypeOfNotNoted");
                self.at("of", |w| w.reference(of, Kind::Object));
            }
            ValueKind::R111SpellDamage { caster, filter } => {
                self.uses("ValueKind", "R111SpellDamage");
                self.at("caster", |w| w.reference(caster, Kind::Player));
                self.at("filter", |w| w.selector(filter));
            }
            _ => {}
        }
    }

    /// Binds the objects a named step moved and the number it moved, which survives a token that ceased to exist, and how
    /// many of them died ("died this way": one exiled instead was moved and did not die).
    fn bind_moved(&mut self, name: &str) {
        self.bind(name, Kind::Object);
        self.scope.moved.insert(name.to_owned(), Kind::Object);
        self.scope.numbers.insert(format!("{name}~moved"));
        self.scope.numbers.insert(format!("{name}~died"));
    }

    /// Binds what a step took or chose, which later steps may ask about even when a branch or a declined choice skipped it.
    fn bind_kept(&mut self, name: &str, kind: Kind) {
        self.bind(name, kind);
        self.scope.moved.insert(name.to_owned(), kind);
    }

    fn bind(&mut self, name: &str, kind: Kind) {
        if !is_name(name) {
            self.problem(format!("`{name}` is not a name (lowercase letters, digits and underscores, starting with a letter)"));
        } else if self.scope.in_scope(name).is_some() {
            self.problem(format!("`{name}` is already bound"));
        } else if let Some(scope) = self.scope.names.last_mut() {
            scope.insert(name.to_owned(), kind);
        }
    }

    // One arm for each kind of reference.
    #[allow(clippy::too_many_lines)]
    fn reference(&mut self, r: &Ref, want: Kind) {
        if *r == Ref::R4700OtherChosen {
            self.uses("Ref", "R4700OtherChosen");
        }
        if *r == Ref::R115Causer {
            self.uses("Ref", "R115Causer");
        }
        if matches!(r, Ref::R111Object(_) | Ref::R6072Source { .. }) {
            self.problem("an object is fixed by the engine and never named in a card file");
        }
        if *r == Ref::CleMaker {
            self.uses("Ref", "CleMaker");
            if !self.cle_in_token {
                self.problem("`CleMaker` is read only by an ability of a described token");
            }
        }
        if matches!(r, Ref::R110Seat(_)) {
            self.problem("a seat is fixed by the engine and never named in a card file");
        }
        if let Ref::R111BlockedController { of, by } = r {
            self.uses("Ref", "R111BlockedController");
            self.at("of", |w| w.reference(of, Kind::Object));
            self.at("by", |w| w.reference(by, Kind::Object));
        }
        if matches!(r, Ref::Ce6GotCounters { .. }) {
            self.uses("Ref", "Ce6GotCounters");
        }
        if let Ref::R111LastDamagedYou(by) = r {
            self.uses("Ref", "R111LastDamagedYou");
            self.at("R111LastDamagedYou", |w| w.selector(by));
        }
        match r {
            Ref::R110Seat(_)
            | Ref::R115Causer
            | Ref::R4700OtherChosen
            | Ref::You
            | Ref::R111LastDamagedYou(_)
            | Ref::R111BlockedController { .. }
            | Ref::Opponents
            | Ref::EachPlayer
            | Ref::AttachedPlayer
            | Ref::Monarch
            | Ref::Spotlit
            | Ref::Chosen
            | Ref::Promised
            | Ref::Attacked
            | Ref::Ce6Attacking
            | Ref::AttackedThisTurn
            | Ref::R6601HighestRollers
            | Ref::MostLife
            | Ref::Teammates
            | Ref::YourTeam
            | Ref::OtherPlayers
            | Ref::R6501PlayersFromYou
            | Ref::ActivePlayer
            | Ref::Chooser
            | Ref::Asker
            | Ref::ModesChooser
            | Ref::Defending => {
                self.expect(Kind::Player, want);
            }
            Ref::This
            | Ref::Attached
            | Ref::Granter
            | Ref::Convoked
            | Ref::Ce6GotCounters { .. }
            | Ref::CleMaker
            | Ref::R111Object(_)
            | Ref::R6072Source { .. } => {
                self.expect(Kind::Object, want);
            }
            Ref::PlayersWhere { who, test } => {
                self.reference(who, Kind::Player);
                self.condition(test);
                self.expect(Kind::Player, want);
            }
            Ref::Seated { of, .. } => {
                self.reference(of, Kind::Player);
                self.expect(Kind::Player, want);
            }
            Ref::R6112FixedPlayer(inner) => {
                self.uses("Ref", "R6112FixedPlayer");
                // Fixed as the resolution that grants the ability runs: it names the event of that resolution.
                let own = self.event.take();
                self.reference(inner, Kind::Player);
                self.event = own;
                self.expect(Kind::Player, want);
            }
            Ref::R6602FromYou => self.expect(Kind::Player, want),
            Ref::Remembered { on, .. } => {
                self.reference(on, Kind::Object);
                self.expect(Kind::Either, want);
            }
            Ref::Delved | Ref::R6702CraftedWith => self.expect(Kind::Object, want),
            Ref::R114ChosenObject => {
                self.uses("Ref", "R114ChosenObject");
                self.expect(Kind::Object, want);
            }
            Ref::LastExiledWith { on, filter } => {
                self.reference(on, Kind::Object);
                self.at("filter", |w| w.selector(filter));
                self.expect(Kind::Object, want);
            }
            Ref::R406PileTop { on } => {
                self.uses("Ref", "R406PileTop");
                self.reference(on, Kind::Object);
                self.expect(Kind::Object, want);
            }
            Ref::Paid => {
                if !self.pays_objects {
                    self.problem("`Paid` needs a cost that takes objects: a sacrifice, a discard, an exile or a tap");
                }
                self.expect(Kind::Object, want);
            }
            Ref::Target(index) => {
                let index = usize::from(*index);
                match self.scope.targets.get(index).map(|t| t.0) {
                    None => {
                        let count = self.scope.targets.len();
                        self.problem(format!(
                            "target {index} does not exist: this ability has {count} target specification(s)"
                        ));
                    }
                    Some(kind) => {
                        self.scope.used.insert(index);
                        self.expect(kind, want);
                    }
                }
            }
            Ref::Triggering | Ref::TriggeringFirst => {
                if !self.scope.in_trigger {
                    self.problem("`Triggering` is only valid in a triggered ability");
                }
                self.names_event(r, want);
            }
            Ref::TriggeringPlayer => {
                if !self.scope.in_trigger {
                    self.problem("`TriggeringPlayer` is only valid in a triggered ability");
                }
                self.names_event(r, want);
                self.expect(Kind::Player, want);
            }
            Ref::Against => {
                if !self.scope.in_trigger {
                    self.problem("`Against` is only valid in a triggered ability");
                }
                self.names_event(r, want);
                self.expect(Kind::Either, want);
            }
            Ref::Affected => {
                if !self.scope.in_static && !self.scope.r5511_entering {
                    self.problem("`Affected` is only valid in the changes of a static ability");
                }
                self.expect(Kind::Object, want);
            }
            Ref::Candidate => {
                if self.scope.tests == 0 {
                    self.problem("`Candidate` is only valid in the amounts of a `Test`");
                }
                self.expect(Kind::Object, want);
            }
            Ref::Dealer | Ref::DealerPlayer => {
                if !self.scope.in_trigger {
                    self.problem("`Dealer` is only valid in a triggered ability");
                } else if !self.scope.dealer {
                    self.problem(
                        "`Dealer` is the source of damage: only a `Damage` replacement has one",
                    );
                }
                self.names_event(r, want);
                self.expect(
                    if *r == Ref::DealerPlayer {
                        Kind::Player
                    } else {
                        Kind::Object
                    },
                    want,
                );
            }
            Ref::Bound(name) => match self.scope.lookup(name) {
                None => self.problem(format!("`{name}` is not bound by an earlier step")),
                Some(kind) => self.expect(kind, want),
            },
            Ref::ControllerOf(inner) | Ref::OwnerOf(inner) => {
                self.expect(Kind::Player, want);
                self.at("of", |w| w.reference(inner, Kind::Object));
            }
            Ref::OpponentsOf(inner) => {
                self.expect(Kind::Player, want);
                self.at("of", |w| w.reference(inner, Kind::Player));
            }
            Ref::OrController(inner) => {
                self.expect(Kind::Player, want);
                self.at("of", |w| w.reference(inner, Kind::Either));
            }
            Ref::Arrived { of, .. } | Ref::Departed(of) | Ref::SourceOf(of) => {
                self.expect(Kind::Object, want);
                self.at("of", |w| w.reference(of, Kind::Object));
            }
            Ref::Each(selector) => {
                self.expect(Kind::Object, want);
                self.selector(selector);
            }
            // A damage recipient reads it (a player and objects together), and an effect on objects reads one of the
            // objects several earlier steps bound ("exile it and the top card of your library ..., then manifest those
            // cards").
            Ref::Union(parts) => {
                let bound_objects =
                    want == Kind::Object && parts.iter().all(|part| matches!(part, Ref::Bound(_)));
                if (want != Kind::Either && !bound_objects) || parts.len() < 2 {
                    self.problem(
                        "a union of references is read only as a damage recipient".to_owned(),
                    );
                }
                let kind = if bound_objects {
                    Kind::Object
                } else {
                    Kind::Either
                };
                for (i, part) in parts.iter().enumerate() {
                    self.at(format!("[{i}]"), |w| w.reference(part, kind));
                }
            }
        }
    }

    fn selector(&mut self, selector: &Selector) {
        for (i, pred) in selector.0.iter().enumerate() {
            self.at(format!("[{i}]"), |w| w.pred(pred));
        }
    }

    /// The atoms over a creature's blocks of this combat and over who played a permanent.
    fn ce6_pred(&mut self, pred: &Pred) {
        match pred {
            Pred::Ce6BlockedThisCombatBy(who) => {
                self.uses("Pred", "Ce6BlockedThisCombatBy");
                self.reference(who, Kind::Object);
            }
            Pred::Ce6PlayedBy(who) => {
                self.uses("Pred", "Ce6PlayedBy");
                self.reference(who, Kind::Player);
            }
            _ => {}
        }
    }

    /// The atoms over how a spell was cast, library position, combat, targeting, a greatest characteristic and suspend.
    fn fe1a_pred(&mut self, pred: &Pred) {
        match pred {
            Pred::WasCast { by, from } => {
                self.uses("Pred", "WasCast");
                if let Some(by) = by {
                    self.at("by", |w| w.reference(by, Kind::Player));
                }
                if from.is_some_and(|zone| zone == ZoneKind::Battlefield) {
                    self.problem(
                        "`WasCast` names the zone a spell was cast from, never the battlefield",
                    );
                }
            }
            Pred::CastWith(_) => self.uses("Pred", "CastWith"),
            Pred::TopOfLibrary => self.uses("Pred", "TopOfLibrary"),
            Pred::HasAdventure => self.uses("Pred", "HasAdventure"),
            Pred::Clread17NotedName => self.uses("Pred", "Clread17NotedName"),
            Pred::Ability(AbilityKind::Cle2Loyalty) => self.uses("Pred", "Ability.Cle2Loyalty"),
            Pred::SingleTarget => self.uses("Pred", "SingleTarget"),
            Pred::TargetsOnlyOnePermanentOrPlayer => {
                self.uses("Pred", "TargetsOnlyOnePermanentOrPlayer");
            }
            Pred::BottomOfLibrary => self.uses("Pred", "BottomOfLibrary"),
            Pred::TopOfGraveyard => self.uses("Pred", "TopOfGraveyard"),
            Pred::Clread19BottomOfGraveyard => self.uses("Pred", "Clread19BottomOfGraveyard"),
            Pred::TopCreatureOfGraveyard => self.uses("Pred", "TopCreatureOfGraveyard"),
            Pred::BlockedBy(who) => {
                self.uses("Pred", "BlockedBy");
                self.reference(who, Kind::Object);
            }
            Pred::BlockedThisTurnBy(who) => {
                self.uses("Pred", "BlockedThisTurnBy");
                self.reference(who, Kind::Object);
            }
            Pred::Ce6BlockedThisCombatBy(_) | Pred::Ce6PlayedBy(_) => self.ce6_pred(pred),
            Pred::CastBefore(who) => {
                self.uses("Pred", "CastBefore");
                self.reference(who, Kind::Object);
            }
            Pred::BandedWith(who) => {
                self.uses("Pred", "BandedWith");
                self.reference(who, Kind::Object);
            }
            Pred::Blocks(who) => {
                self.uses("Pred", "Blocks");
                self.reference(who, Kind::Object);
            }
            Pred::TargetedBy(who) => {
                self.uses("Pred", "TargetedBy");
                self.reference(who, Kind::Object);
            }
            Pred::Lc4PaidWith(who) => {
                self.uses("Pred", "Lc4PaidWith");
                self.reference(who, Kind::Object);
            }
            Pred::R113CopyOf(who) => {
                self.uses("Pred", "R113CopyOf");
                self.reference(who, Kind::Object);
            }
            Pred::R114CouldTarget(who) => {
                self.uses("Pred", "R114CouldTarget");
                self.reference(who, Kind::Object);
            }
            Pred::CardIs(inner) => {
                self.uses("Pred", "CardIs");
                self.selector(inner);
            }
            Pred::R114TargetsOnlyOne(inner) => {
                self.uses("Pred", "R114TargetsOnlyOne");
                self.selector(inner);
            }
            Pred::FromSource(source) => {
                self.uses("Pred", "FromSource");
                self.at("source", |w| w.selector(source));
            }
            Pred::GreatestAmong { group, .. } => {
                self.uses("Pred", "GreatestAmong");
                self.at("group", |w| w.selector(group));
            }
            Pred::HasKeywordNamed(name) => {
                self.uses("Pred", "HasKeywordNamed");
                if !Keyword::NAMES.contains(&name.as_str())
                    && !crate::macros::is_keyword(&name.to_lowercase())
                {
                    self.problem(format!("`{name}` is not a keyword"));
                }
            }
            Pred::LeastAmong { group, .. } => {
                self.uses("Pred", "LeastAmong");
                self.at("group", |w| w.selector(group));
            }
            Pred::Kicked => self.uses("Pred", "Kicked"),
            Pred::R113HasWay(_) => self.uses("Pred", "R113HasWay"),
            Pred::R112Modal => self.uses("Pred", "R112Modal"),
            Pred::R119CanBeBeamedUp => self.uses("Pred", "R119CanBeBeamedUp"),
            Pred::AdditionalCostPaid => self.uses("Pred", "AdditionalCostPaid"),
            Pred::CounterCount { .. } => self.uses("Pred", "CounterCount"),
            Pred::Foretold => self.uses("Pred", "Foretold"),
            Pred::HasName => self.uses("Pred", "HasName"),
            _ => self.uses("Pred", "Suspended"),
        }
    }

    /// The predicate atoms of the open selector language, each a `Pred.<Name>` primitive the engine must run.
    fn w21a_pred(&mut self, pred: &Pred) {
        match pred {
            Pred::Modified => self.uses("Pred", "Modified"),
            Pred::RingBearer => self.uses("Pred", "RingBearer"),
            Pred::FaceDown => self.uses("Pred", "FaceDown"),
            Pred::SpentFrom { .. } => self.uses("Pred", "SpentFrom"),
            Pred::R113SnowOfOwnColor => self.uses("Pred", "R113SnowOfOwnColor"),
            Pred::ManaFrom(r) => {
                self.uses("Pred", "ManaFrom");
                self.reference(r, Kind::Object);
            }
            Pred::TargetsPlayer(who) => {
                self.uses("Pred", "TargetsPlayer");
                self.at("TargetsPlayer", |w| w.reference(who, Kind::Player));
            }
            Pred::ArrivedFrom(_) => self.uses("Pred", "ArrivedFrom"),
            Pred::GravedThisCombat => self.uses("Pred", "GravedThisCombat"),
            Pred::R6500StartedTurnUntapped => self.uses("Pred", "R6500StartedTurnUntapped"),
            Pred::SharesColorWithLastCast => self.uses("Pred", "SharesColorWithLastCast"),
            Pred::CouldAttackThisTurn => self.uses("Pred", "CouldAttackThisTurn"),
            Pred::ArrivedThisTurn => self.uses("Pred", "ArrivedThisTurn"),
            _ => self.uses("Pred", "GravedThisTurn"),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn pred(&mut self, pred: &Pred) {
        match pred {
            Pred::R4700TopOfGraveyard { among, .. } => {
                self.uses("Pred", "R4700TopOfGraveyard");
                self.at("among", |w| w.selector(among));
            }
            Pred::Subtype(subtype) => self.known_subtype(subtype),
            Pred::HasAbility(_) => self.uses("Pred", "HasAbility"),
            Pred::HasThisAbility(ability) => {
                self.uses("Pred", "HasThisAbility");
                self.at("HasThisAbility", |w| w.granted(ability));
            }
            Pred::R702185Warped => self.uses("Pred", "R702185Warped"),
            Pred::CanGetCounter(_) => self.uses("Pred", "CanGetCounter"),
            Pred::Drafted(_) => self.uses("Pred", "Drafted"),
            Pred::ControlledBy(r)
            | Pred::OwnedBy(r)
            | Pred::ExiledBy(r)
            | Pred::ProtectedBy(r)
            | Pred::DamagedThisTurnBy(r)
            | Pred::R117SurveilledBy(r)
            | Pred::AttackingPlayer(r)
            | Pred::AttackingPlaneswalkerOf(r)
            | Pred::AttackingPlayerOrPlaneswalker(r) => {
                self.reference(r, Kind::Player);
            }
            // The objects a share names are read with the object tested as `Candidate`.
            Pred::SharesName(r)
            | Pred::SharesType(r)
            | Pred::SharesColor(r)
            | Pred::SharesTypeOf { with: r, .. }
            | Pred::SharesManaValue(r)
            | Pred::R117SharesBasicLandType(r) => {
                self.scope.tests += 1;
                self.reference(r, Kind::Object);
                self.scope.tests -= 1;
            }
            Pred::SameCard(Ref::Bound(name))
                if self.scope.lookup(name).is_none()
                    && self.r6112_granted_outer.as_ref().is_some_and(|outer| {
                        outer
                            .lookup(name)
                            .is_some_and(|kind| kind.fits(Kind::Object))
                    }) => {}
            Pred::Is(r)
            | Pred::SourceOf(r)
            | Pred::SharesSubtype(r)
            | Pred::SharesLandType(r)
            | Pred::SharesCreatureTypeWithEach(r)
            | Pred::ExiledWith(r)
            | Pred::P170LeftExileWith(r)
            | Pred::R114ExiledByThem(r)
            | Pred::R114EnlistedBy(r)
            | Pred::EncodedWith(r)
            | Pred::HauntedBy(r)
            | Pred::Crewed(r)
            | Pred::Saddled(r)
            | Pred::DamagedBy(r)
            | Pred::PairedWith(r)
            | Pred::SameCard(r) => {
                self.reference(r, Kind::Object);
            }
            // Asking for a macro keyword does not give the abilities it expands to (Flanking asks for Flanking).
            Pred::HasKeyword(keyword @ Keyword::Macro { .. }) => {
                self.uses("Keyword", &tag_of(keyword));
            }
            Pred::HasKeyword(keyword) => self.keyword(keyword),
            // An Aura is attached to a permanent, or to a player it enchants ("Curses attached to you").
            Pred::AttachedTo(r) => self.reference(r, Kind::Either),
            Pred::EnchantableBy(r) | Pred::CanEnchant(r) => self.reference(r, Kind::Object),
            Pred::ChosenAs(name)
            | Pred::R6600OnlyControllersColor(name)
            | Pred::P170aInSector(name) => self.chosen_as(name),
            Pred::Named(name) => self
                .names
                .push((self.face, self.current_path(), name.clone())),
            Pred::Compare { to, .. } => {
                self.at("to", |w| w.amount(to));
            }
            Pred::R113Parity { .. } => self.uses("Pred", "R113Parity"),
            Pred::TotalAtMost { most, .. } => {
                self.uses("Pred", "TotalAtMost");
                self.at("most", |w| w.amount(most));
            }
            Pred::Test { left, right, .. } => {
                self.uses("Pred", "Test");
                self.scope.tests += 1;
                self.at("left", |w| w.amount(left));
                self.at("right", |w| w.amount(right));
                self.scope.tests -= 1;
            }
            Pred::CastFrom(zone) => {
                if !matches!(
                    zone,
                    ZoneKind::Hand
                        | ZoneKind::Graveyard
                        | ZoneKind::Exile
                        | ZoneKind::Library
                        | ZoneKind::Command
                ) {
                    self.problem("`CastFrom` names a hand, a graveyard, exile, a library or the command zone");
                }
            }
            Pred::DidThisTurn { by, to, .. } => {
                self.uses("Pred", "DidThisTurn");
                if let Some(by) = by {
                    self.at("by", |w| w.reference(by, Kind::Player));
                }
                if let Some(to) = to {
                    self.at("to", |w| w.reference(to, Kind::Either));
                }
            }
            Pred::EnteredSinceLastTurn(who) => {
                self.uses("Pred", "EnteredSinceLastTurn");
                self.at("EnteredSinceLastTurn", |w| w.reference(who, Kind::Player));
            }
            Pred::BlockedThisTurn(with) => {
                self.uses("Pred", "BlockedThisTurn");
                self.at("BlockedThisTurn", |w| w.selector(with));
            }
            Pred::R6100DamagedThisGameBy(by) => {
                self.uses("Pred", "R6100DamagedThisGameBy");
                self.at("R6100DamagedThisGameBy", |w| w.selector(by));
            }
            Pred::DealtDamageThisTurn(to) => {
                self.uses("Pred", "DealtDamageThisTurn");
                self.at("DealtDamageThisTurn", |w| w.selector(to));
            }
            Pred::HasAttached(inner) if self.mp5_left && *inner == Selector::this() => {
                self.problem(
                    "nothing has the source attached once it left: what it was attached to is `Attached`",
                );
            }
            Pred::Targeting(inner) | Pred::HasAttached(inner) | Pred::AbilityFrom(inner) => {
                self.selector(inner);
            }
            Pred::R6104TargetsOnly(inner) => {
                self.uses("Pred", "R6104TargetsOnly");
                self.selector(inner);
            }
            Pred::Modified
            | Pred::RingBearer
            | Pred::FaceDown
            | Pred::TargetsPlayer(_)
            | Pred::SpentFrom { .. }
            | Pred::R113SnowOfOwnColor
            | Pred::ManaFrom(_)
            | Pred::GravedThisTurn
            | Pred::GravedThisCombat
            | Pred::R6500StartedTurnUntapped
            | Pred::SharesColorWithLastCast
            | Pred::CouldAttackThisTurn
            | Pred::ArrivedThisTurn
            | Pred::ArrivedFrom(_) => {
                self.w21a_pred(pred);
            }
            Pred::WasCast { .. }
            | Pred::CastWith(_)
            | Pred::TopOfLibrary
            | Pred::HasAdventure
            | Pred::Clread17NotedName
            | Pred::Ability(AbilityKind::Cle2Loyalty)
            | Pred::BottomOfLibrary
            | Pred::TopOfGraveyard
            | Pred::Clread19BottomOfGraveyard
            | Pred::TopCreatureOfGraveyard
            | Pred::BlockedBy(_)
            | Pred::BlockedThisTurnBy(_)
            | Pred::Ce6BlockedThisCombatBy(_)
            | Pred::Ce6PlayedBy(_)
            | Pred::CastBefore(_)
            | Pred::BandedWith(_)
            | Pred::Blocks(_)
            | Pred::TargetedBy(_)
            | Pred::Lc4PaidWith(_)
            | Pred::R113CopyOf(_)
            | Pred::R114CouldTarget(_)
            | Pred::R114TargetsOnlyOne(_)
            | Pred::CardIs(_)
            | Pred::FromSource(_)
            | Pred::SingleTarget
            | Pred::TargetsOnlyOnePermanentOrPlayer
            | Pred::GreatestAmong { .. }
            | Pred::LeastAmong { .. }
            | Pred::HasKeywordNamed(_)
            | Pred::R113HasWay(_)
            | Pred::Kicked
            | Pred::R112Modal
            | Pred::R119CanBeBeamedUp
            | Pred::AdditionalCostPaid
            | Pred::CounterCount { .. }
            | Pred::Foretold
            | Pred::HasName
            | Pred::Suspended => self.fe1a_pred(pred),
            Pred::Not(inner) => self.pred(inner),
            Pred::AnyOf(preds) => {
                if preds.is_empty() {
                    self.problem("`AnyOf` needs at least one predicate");
                }
                for (i, inner) in preds.iter().enumerate() {
                    self.at(format!("[{i}]"), |w| w.pred(inner));
                }
            }
            Pred::R117AllOf(preds) => {
                self.uses("Pred", "R117AllOf");
                if preds.len() < 2 {
                    self.problem("`R117AllOf` needs at least two predicates");
                }
                for (i, inner) in preds.iter().enumerate() {
                    self.at(format!("[{i}]"), |w| w.pred(inner));
                }
            }
            Pred::Apart(rule) => {
                self.uses("Pred", "Apart");
                if !matches!(
                    rule,
                    TargetSet::DifferentNames
                        | TargetSet::DifferentPowers
                        | TargetSet::DifferentManaValues
                ) {
                    self.problem("objects taken apart differ in names, powers or mana values");
                }
            }
            Pred::This
            | Pred::Other
            | Pred::Type(_)
            | Pred::Supertype(_)
            | Pred::Color(_)
            | Pred::Colorless
            | Pred::OutsideCommanderIdentity
            | Pred::Token
            | Pred::Commander
            | Pred::Spell
            | Pred::CanBeSacrificed
            | Pred::Dungeon
            | Pred::Emblem
            | Pred::Ability(_)
            | Pred::Tapped
            | Pred::Untapped
            | Pred::Monstrous
            | Pred::Renowned
            | Pred::Prepared
            | Pred::Suspected
            | Pred::Solved
            | Pred::CouldProduce(_)
            | Pred::Stickered
            | Pred::WithSticker(_)
            | Pred::Harnessed
            | Pred::R6008PaidBySpent
            | Pred::FoughtSinceYourLastUpkeep { .. }
            | Pred::DoubleFaced
            | Pred::Transformed
            | Pred::Paired
            | Pred::EnteredThisTurn
            | Pred::SummoningSick
            | Pred::Clread21NewToController
            | Pred::R114Enlisted
            | Pred::MilledThisTurn
            | Pred::DiscardedThisTurn
            | Pred::DrawnThisTurn
            | Pred::LastDrawnThisTurn
            | Pred::DamagedThisTurn
            | Pred::AttackedThisTurn
            | Pred::AttackedLastTurn
            | Pred::DealtDamageYet
            | Pred::DealtCombatDamageYet
            | Pred::DamagedThisWay
            | Pred::NthCastThisTurn(_)
            | Pred::Attacking
            | Pred::AttackingAlone
            | Pred::Clread22BlockingAlone
            | Pred::AttackingBattle
            | Pred::Blocking
            | Pred::Unblocked
            | Pred::Blocked
            | Pred::HasCounter(_)
            | Pred::HasAnyCounter
            | Pred::ChosenColor
            | Pred::R112SharesColorWithSpent
            | Pred::R121SharesColorWithMade
            | Pred::XInCost
            | Pred::PhyrexianInCost
            | Pred::GenericCost(_)
            | Pred::Goaded
            | Pred::ChosenSubtype
            | Pred::NthChosenLandType(_)
            | Pred::ChosenName
            | Pred::OriginallyPrintedIn(_)
            | Pred::In(_) => {}
        }
    }

    /// The amounts that read the optional costs paid: the kicks and the gift promised.
    fn paid_amount(&mut self, amount: &Amount) {
        if *amount == Amount::Devoured {
            self.uses("Amount", "Devoured");
            if !self.w7e_has_devour {
                self.problem("`Devoured` needs a Devour keyword on the card");
            }
        } else if *amount == Amount::Kicks {
            self.uses("Amount", "Kicks");
            if !self.has_kicker {
                self.problem("`Kicks` needs a Kicker or Multikicker keyword on the card");
            }
        } else if *amount == Amount::AdditionalPaid {
            self.uses("Amount", "AdditionalPaid");
            if !self.has_additional_cost {
                self.problem("`AdditionalPaid` needs an additional cost the caster may pay");
            }
        } else {
            self.uses("Amount", "Promised");
            if !self.has_additional_cost {
                self.problem("`Promised` needs a Gift keyword on the card");
            }
        }
    }

    /// An amount that counts something of the players a reference names.
    fn player_amount(&mut self, name: &str, who: &Ref) {
        self.uses("Amount", name);
        self.at(name, |w| w.reference(who, Kind::Player));
    }

    /// The targets of the triggering spell or ability, which only a triggered ability has.
    fn triggering_targets(&mut self) {
        self.uses("Amount", "TriggeringTargets");
        if !self.scope.in_trigger {
            self.problem("`TriggeringTargets` is only valid in a triggered ability");
        }
    }

    /// A condition about the players a reference names: a designation they hold or their speed.
    fn player_condition(&mut self, name: &str, who: &Ref) {
        self.uses("Condition", name);
        self.at(name, |w| w.reference(who, Kind::Player));
    }

    /// The conditions of the r119-01 pack: a starting deck of a player and the card types shared by objects.
    fn r119_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::R119StartingDeck { who, .. } => {
                self.player_condition("R119StartingDeck", who);
            }
            Condition::R119ShareCardType(what) => {
                self.uses("Condition", "R119ShareCardType");
                self.at("R119ShareCardType", |w| w.reference(what, Kind::Object));
            }
            _ => {}
        }
    }

    /// The player conditions of the r55-21 pack: the Ring's temptations (1 to 4), the fastest player and a dungeon
    /// completed by name.
    fn r5521_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::RingTempted { who, times } => {
                if !(1..=4).contains(times) {
                    self.problem("`RingTempted` counts 1 to 4 temptations (the Ring's level)");
                }
                self.player_condition("RingTempted", who);
            }
            Condition::FastestPlayer(who) => self.player_condition("FastestPlayer", who),
            Condition::CompletedNamedDungeon { who, dungeon } => {
                if !crate::w11d_dungeon::w11d_dungeons()
                    .is_ok_and(|all| all.iter().any(|known| known.name == *dungeon))
                {
                    self.problem("`CompletedNamedDungeon` names no known dungeon");
                }
                self.player_condition("CompletedNamedDungeon", who);
            }
            _ => {}
        }
    }

    /// The fewest cards in a hand of the players a reference names, and the life lost or the dice rolled by the resolving
    /// ability.
    fn hand_or_life_lost(&mut self, amount: &Amount) {
        match amount {
            Amount::LowestHand(who) => self.player_amount("LowestHand", who),
            Amount::DieResult(which) => {
                self.uses("Amount", "DieResult");
                if *which == crate::value::DieResult::Distinct {
                    self.uses("Amount", "DieResult.Distinct");
                }
            }
            Amount::DamageDealtThisWay => self.uses("Amount", "DamageDealtThisWay"),
            Amount::R6702FlipStakes => self.uses("Amount", "R6702FlipStakes"),
            _ => self.uses("Amount", "LifeLostThisWay"),
        }
    }

    /// A count of the turn: of players for the tallies of players, of one object for the times counters were put on it.
    fn tallied(&mut self, who: &Ref, what: TurnTally) {
        if what == TurnTally::CountersPut {
            self.uses("Amount", "Tallied");
            self.at("Tallied", |w| w.reference(who, Kind::Object));
        } else if what == TurnTally::DamageDealtTo {
            self.uses("Amount", "Tallied");
            self.at("Tallied", |w| w.reference(who, Kind::Either));
        } else {
            self.player_amount("Tallied", who);
        }
    }

    /// The two amounts of a quotient or a difference, each a share when the whole is.
    fn g13a_two(&mut self, sharing: bool, of: &Amount, by: &Amount) {
        self.amounting = Amounting::of(sharing);
        self.at("of", |w| w.amount(of));
        self.amounting = Amounting::of(sharing);
        self.at("by", |w| w.amount(by));
    }

    /// An X: the effects and targets of the spell or ability that has the X read it, and so do the delayed triggers it sets
    /// up and, for a permanent, its enters trigger and the counters it enters with (CR 107.3m); what else it creates or
    /// carries does not remember it. An alternative cost of a spell reads the X announced as it is cast (CR 601.2b).
    fn x_amount(&mut self) {
        if !self.x_free && !self.counts_x {
            self.x_uses.push((self.face, self.current_path()));
        }
        if self.r379_alt_x {
            self.uses("Cost", "Alternative.X");
        } else if !self.x_now {
            self.uses("Amount", "X.Elsewhere");
        }
    }

    #[allow(clippy::too_many_lines)]
    fn amount(&mut self, amount: &Amount) {
        // Only the amount of damage or counters, or a sum or even share made of it, can be a recipient's share.
        let sharing = std::mem::take(&mut self.amounting) == Amounting::Shared;
        match amount {
            Amount::Fixed(_) | Amount::Chosen => {}
            Amount::ChosenAs(name) => self.chosen_as(name),
            Amount::X => self.x_amount(),
            Amount::Count(selector) => self.selector(selector),
            Amount::Stat { of, stat } => self.r374_stat_of(of, *stat),
            Amount::CastsFromCommand(of) => {
                self.at("of", |w| w.reference(of, Kind::Object));
            }
            Amount::Life(who) => self.reference(who, Kind::Player),
            Amount::CommanderCasts(who) => self.player_amount("CommanderCasts", who),
            Amount::Counters { on, .. } | Amount::AnyCounters(on) => {
                self.at("on", |w| w.reference(on, Kind::Either));
            }
            Amount::Sum(parts) | Amount::Product(parts) => {
                for (i, part) in parts.iter().enumerate() {
                    self.amounting = Amounting::of(sharing);
                    self.at(format!("[{i}]"), |w| w.amount(part));
                }
            }
            Amount::Times { of, .. }
            | Amount::Half { of, .. }
            | Amount::TwoToThe(of)
            | Amount::AtMost { of, .. } => {
                self.amounting = Amounting::of(sharing);
                self.at("of", |w| w.amount(of));
            }
            Amount::Quotient { of, by, .. } | Amount::Difference(of, by) => {
                self.g13a_two(sharing, of, by);
            }
            Amount::Divided => {
                if !sharing {
                    self.uses("Amount", "Divided.Elsewhere");
                }
                if !self.scope.targets.iter().any(|t| t.1) {
                    self.problem("`Divided` needs a target specification with `divide`");
                }
            }
            Amount::EvenShare(total) => {
                if !sharing {
                    self.uses("Amount", "EvenShare.Elsewhere");
                }
                if !self.scope.targets.iter().any(|t| t.2) {
                    self.problem(
                        "`EvenShare` needs a target specification with more than one target",
                    );
                }
                self.amounting = Amounting::of(sharing);
                self.amount(total);
            }
            Amount::TargetCount(index) => {
                let index = usize::from(*index);
                if index < self.scope.targets.len() {
                    self.scope.used.insert(index);
                } else {
                    self.problem(format!("target {index} does not exist"));
                }
            }
            Amount::Devotion(colors) => {
                self.uses("Amount", "Devotion");
                if colors.is_empty() {
                    self.problem("devotion is to at least one color");
                }
            }
            Amount::Greatest { of, .. } => {
                self.uses("Amount", "Greatest");
                self.at("of", |w| w.selector(of));
            }
            Amount::GreatestCast { who, of, .. } => {
                self.player_amount("GreatestCast", who);
                self.at("of", |w| w.selector(of));
            }
            Amount::Total { of, .. } => {
                self.uses("Amount", "Total");
                self.at("of", |w| w.selector(of));
            }
            Amount::Distinct { of, stat } => self.r374_distinct_of(of, *stat),
            Amount::CardTypes(of) => self.w2c_selector_amount("CardTypes", of),
            Amount::R6702CardTypesOf(of) => {
                self.uses("Amount", "R6702CardTypesOf");
                self.at("of", |w| w.reference(of, Kind::Object));
            }
            Amount::Destroyed(of) => self.w2c_selector_amount("Destroyed", of),
            Amount::CleDied(of) => self.w2c_selector_amount("CleDied", of),
            Amount::Exiled(of) => self.w2c_selector_amount("Exiled", of),
            Amount::PhasedOut(of) => self.w2c_selector_amount("PhasedOut", of),
            Amount::Players(who) => self.player_amount("Players", who),
            Amount::HighestLife(who) => self.player_amount("HighestLife", who),
            Amount::LowestLife(who) => self.player_amount("LowestLife", who),
            Amount::LowestHand(_)
            | Amount::LifeLostThisWay
            | Amount::R6702FlipStakes
            | Amount::DamageDealtThisWay
            | Amount::DieResult(_) => {
                self.hand_or_life_lost(amount);
            }
            Amount::Kicks | Amount::Promised | Amount::Devoured => self.paid_amount(amount),
            Amount::R6500DevouredMatching(filter) => {
                self.uses("Amount", "R6500DevouredMatching");
                if !self.w7e_has_devour {
                    self.problem("`R6500DevouredMatching` needs a Devour keyword on the card");
                }
                self.at("R6500DevouredMatching", |w| w.selector(filter));
            }
            Amount::RemovedThisWay(counter) => self.ep29_removed(counter),
            Amount::Bound(name) => {
                if !self.scope.numbers.contains(name) {
                    self.problem(format!("`{name}` is not a number kept by an earlier `Let`"));
                }
            }
            Amount::PermanentsGraved => self.uses("Amount", "PermanentsGraved"),
            Amount::Tallied { who, what } => self.tallied(who, *what),
            Amount::Triggering => self.c11e_triggering(),
            _ => self.general_amount(amount),
        }
    }

    /// The counters the cost of the ability removed from its source ("for each charge counter removed this way").
    fn ep29_removed(&mut self, counter: &crate::value::CounterKind) {
        self.uses("Amount", "RemovedThisWay");
        if !self.ep29_removes.contains(counter) {
            self.problem(
                "`RemovedThisWay` needs an activated ability whose cost removes counters of that kind from its source",
            );
        }
    }

    /// `Amount::Stat`: the object, and the characteristic when only some engines read it.
    fn r374_stat_of(&mut self, of: &Ref, stat: StatKind) {
        self.at("of", |w| w.reference(of, Kind::Object));
        self.r374_stat(stat);
    }

    /// `Amount::Distinct`: the objects, and the characteristic when only some engines read it.
    fn r374_distinct_of(&mut self, of: &Selector, stat: StatKind) {
        self.w2c_selector_amount("Distinct", of);
        self.r374_stat(stat);
    }

    /// Names a characteristic only some engines read (`StatKind::R374*`).
    fn r374_stat(&mut self, stat: StatKind) {
        let name = match stat {
            StatKind::R374Types => "R374Types",
            StatKind::R374CreatureTypes => "R374CreatureTypes",
            StatKind::R374Bushido => "R374Bushido",
            StatKind::R374Toxic => "R374Toxic",
            StatKind::R374ManaCost => "R374ManaCost",
            StatKind::R374ColorSet => "R374ColorSet",
            StatKind::R4700ChosenColors => "R4700ChosenColors",
            StatKind::R6018PermanentTypes => "R6018PermanentTypes",
            StatKind::R6104LifePaid => "R6104LifePaid",
            StatKind::R6500StationValue => "R6500StationValue",
            StatKind::R112ModesChosen => "R112ModesChosen",
            StatKind::R107GenericMana => "R107GenericMana",
            _ => return,
        };
        self.uses("Stat", name);
    }

    /// The amounts of the general kinds: a logged tally, the commanders' colors, the turn and the targets of the trigger.
    #[allow(clippy::too_many_lines)]
    fn general_amount(&mut self, amount: &Amount) {
        match amount {
            Amount::Drafted(_) => self.uses("Amount", "Drafted"),
            Amount::AdditionalPaid => self.paid_amount(amount),
            Amount::R117AdditionalPaidWith(_) => {
                self.uses("Amount", "R117AdditionalPaidWith");
                if !self.has_additional_cost {
                    self.problem(
                        "`R117AdditionalPaidWith` needs an additional cost the caster may pay",
                    );
                }
            }
            Amount::KeywordPaid(_) => self.uses("Amount", "KeywordPaid"),
            Amount::CardsAbove { filter, .. } => self.w2c_selector_amount("CardsAbove", filter),
            Amount::ManaSymbols { of, .. } => self.at("of", |w| w.reference(of, Kind::Object)),
            Amount::SourcesDealtDamage(who) => self.player_amount("SourcesDealtDamage", who),
            Amount::MostDamageBySource(who) => self.player_amount("MostDamageBySource", who),
            Amount::R110MostDamageToOne => self.uses("Amount", "R110MostDamageToOne"),
            Amount::R110RemovedThisWay(_) => self.uses("Amount", "R110RemovedThisWay"),
            Amount::R119PutThisWay(_) => self.uses("Amount", "R119PutThisWay"),
            Amount::TallyTo { event, to, filter } => {
                self.uses("Amount", "TallyTo");
                if !event.keeps_whom() {
                    self.problem(
                        "the turn's log does not keep whom that kind of event was done to",
                    );
                }
                self.at("to", |w| w.reference(to, Kind::Either));
                self.at("filter", |w| w.selector(filter));
            }
            Amount::CountersPutOn { on, by, .. } => {
                self.uses("Amount", "CountersPutOn");
                self.at("on", |w| w.reference(on, Kind::Object));
                if let Some(by) = by {
                    self.at("by", |w| w.reference(by, Kind::Player));
                }
            }
            Amount::CardsEverExiledWith(on) => {
                self.uses("Amount", "CardsEverExiledWith");
                self.reference(on, Kind::Object);
            }
            Amount::Tally { who, filter, event } => {
                self.player_amount("Tally", who);
                // The turn's log keeps an activation under its own kind, never under a group of kinds.
                if matches!(
                    event,
                    crate::value::TallyEvent::KindActivated(
                        crate::ability::ActivationKind::Any
                            | crate::ability::ActivationKind::AnyButLoyalty
                            | crate::ability::ActivationKind::Every
                            | crate::ability::ActivationKind::TapCost
                            | crate::ability::ActivationKind::Mana
                    )
                ) {
                    self.problem(
                        "an activation is counted under its own kind; `Activated` counts them all",
                    );
                }
                self.at("filter", |w| w.selector(filter));
            }
            Amount::DividedUpTo(_) => {
                self.problem("`DividedUpTo` is only what a target specification divides");
            }
            Amount::R374AtMost(inner, _) => {
                self.uses("Amount", "R374AtMost");
                self.at("0", |w| w.amount(inner));
            }
            Amount::R112NumberChosen { name, by } => {
                self.uses("Amount", "R112NumberChosen");
                self.at("as", |w| w.chosen_as(name));
                self.at("by", |w| w.reference(by, Kind::Player));
            }
            Amount::R112GroupedThisTurn => self.uses("Amount", "R112GroupedThisTurn"),
            Amount::R112MostAlike { on, .. } => {
                self.uses("Amount", "R112MostAlike");
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::R113Stored { on, .. } => {
                self.uses("Amount", "R113Stored");
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::R113GreatestNoted { on } => {
                self.uses("Amount", "R113GreatestNoted");
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::R113NotedWords { on } => {
                self.uses("Amount", "R113NotedWords");
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::R113SharesWithAnother { of, .. } => {
                self.uses("Amount", "R113SharesWithAnother");
                self.at("of", |w| w.reference(of, Kind::Object));
            }
            Amount::R117GreatestOf { of, .. } => {
                self.uses("Amount", "R117GreatestOf");
                self.at("of", |w| w.reference(of, Kind::Object));
            }
            Amount::Ce6Doubling(inner) => {
                self.uses("Amount", "Ce6Doubling");
                self.at("inner", |w| w.amount(inner));
            }
            Amount::Ce6DealtThisWayTo(to) => {
                self.uses("Amount", "Ce6DealtThisWayTo");
                self.at("to", |w| w.reference(to, Kind::Either));
            }
            Amount::CountedAsCast(inner) => {
                self.uses("Amount", "CountedAsCast");
                self.at("inner", |w| w.amount(inner));
            }
            Amount::Mutations(of) => {
                self.uses("Amount", "Mutations");
                self.at("of", |w| w.reference(of, Kind::Either));
            }
            Amount::Largest { who, of } => {
                self.player_amount("Largest", who);
                self.at("of", |w| w.selector(of));
            }
            Amount::Smallest { who, of } => {
                self.player_amount("Smallest", who);
                self.at("of", |w| w.selector(of));
            }
            Amount::HighestCounters { who, .. } => self.player_amount("HighestCounters", who),
            Amount::StartingLife(who) => self.player_amount("StartingLife", who),
            Amount::TurnsTaken(who) => self.player_amount("TurnsTaken", who),
            Amount::LifeAsTurnBegan(who) => self.player_amount("LifeAsTurnBegan", who),
            Amount::CastLastTurn(who) => self.player_amount("CastLastTurn", who),
            Amount::TalliedLastTurn { who, what } => {
                if matches!(
                    what,
                    TurnTally::CountersPut
                        | TurnTally::DamageDealtTo
                        | TurnTally::DungeonsCompleted
                        | TurnTally::Clread17DungeonsNamed
                        | TurnTally::SpellsCastThisGame
                        | TurnTally::R115AttackPower
                        | TurnTally::ClfrstAttacksOfPower(_)
                ) {
                    self.problem("last turn is kept for the counts of players only");
                }
                self.player_amount("TalliedLastTurn", who);
            }
            Amount::Party(who) => self.player_amount("Party", who),
            Amount::CastWith(_) => self.uses("Amount", "CastWith"),
            Amount::ColorsSpent => self.uses("Amount", "ColorsSpent"),
            Amount::Remembered { on, per, .. } => {
                self.uses("Amount", "Remembered");
                self.at("on", |w| w.reference(on, Kind::Object));
                if let Some(per) = per {
                    self.at("per", |w| w.reference(per, Kind::Player));
                }
            }
            Amount::DamageDealtByTo { by, to } => {
                self.uses("Amount", "DamageDealtByTo");
                self.at("by", |w| w.reference(by, Kind::Object));
                self.at("to", |w| w.reference(to, Kind::Either));
            }
            Amount::DamageToFromPlayers { to, players } => {
                self.uses("Amount", "DamageToFromPlayers");
                self.at("to", |w| w.reference(to, Kind::Either));
                self.at("players", |w| w.reference(players, Kind::Player));
            }
            Amount::DamageToFromSources { to, by } => {
                self.uses("Amount", "DamageToFromSources");
                self.at("to", |w| w.reference(to, Kind::Either));
                self.at("by", |w| w.selector(by));
            }
            Amount::DamageDealers { to, by, combat: _ } => {
                self.uses("Amount", "DamageDealers");
                self.at("to", |w| w.reference(to, Kind::Either));
                self.at("by", |w| w.selector(by));
            }
            Amount::CommanderColors(who) => self.player_amount("CommanderColors", who),
            Amount::Speed(who) => self.player_amount("Speed", who),
            Amount::TriggeringTargets => self.triggering_targets(),
            Amount::TurnNumber => self.uses("Amount", "TurnNumber"),
            Amount::Stickers { on, .. } => {
                self.uses("Amount", "Stickers");
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::StickerVowels => self.uses("Amount", "StickerVowels"),
            Amount::NameStickers { on, .. } => {
                self.uses("Amount", "NameStickers");
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::StickerStats { on, stat } => {
                self.uses("Amount", "StickerStats");
                if !matches!(
                    stat,
                    crate::value::StatKind::Power | crate::value::StatKind::Toughness
                ) {
                    self.problem("a sticker has only a power and a toughness");
                }
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::StickerLetters { on, letter } => {
                self.uses("Amount", "StickerLetters");
                if letter.len() != 1 || !letter.chars().all(|c| c.is_ascii_lowercase()) {
                    self.problem("a letter is one of a to z, lowercase");
                }
                self.at("on", |w| w.reference(on, Kind::Object));
            }
            Amount::CastSameNameThisGame(who) => self.player_amount("CastSameNameThisGame", who),
            Amount::CycledSameNameThisGame(who) => {
                self.player_amount("CycledSameNameThisGame", who);
            }
            Amount::R122CascadeLands => self.uses("Amount", "R122CascadeLands"),
            Amount::TallyLastTurn { event, who, filter }
            | Amount::TallyTypes { event, who, filter }
            | Amount::TallyTotal {
                event, who, filter, ..
            } => {
                let tag = match amount {
                    Amount::TallyTotal { .. } => "TallyTotal",
                    Amount::TallyTypes { .. } => "TallyTypes",
                    _ => "TallyLastTurn",
                };
                self.uses("Amount", tag);
                if matches!(
                    event,
                    crate::value::TallyEvent::Damaged
                        | crate::value::TallyEvent::Attacked
                        | crate::value::TallyEvent::Blocked
                        | crate::value::TallyEvent::Activated
                        | crate::value::TallyEvent::KindActivated(_)
                        | crate::value::TallyEvent::R6024ActivatedTargeting
                        | crate::value::TallyEvent::CountersPut
                        | crate::value::TallyEvent::PlusOneCountersPut
                ) {
                    self.problem("only the kinds kept as objects are read last turn or added up");
                }
                self.at("who", |w| w.reference(who, Kind::Player));
                self.at("filter", |w| w.selector(filter));
            }
            Amount::PlayersLost => self.uses("Amount", "PlayersLost"),
            Amount::CastTargets => self.uses("Amount", "CastTargets"),
            Amount::CastTargetsOf(selector) => {
                self.uses("Amount", "CastTargetsOf");
                self.at("CastTargetsOf", |w| w.selector(selector));
            }
            Amount::When {
                condition,
                then,
                otherwise,
            } => {
                self.uses("Amount", "When");
                self.at("condition", |w| w.condition(condition));
                self.at("then", |w| w.amount(then));
                self.at("otherwise", |w| w.amount(otherwise));
            }
            Amount::ManaSpent { of, from } => {
                self.uses("Amount", "ManaSpent");
                if of.is_some() && from.is_some() {
                    self.problem("`ManaSpent` counts the mana of one type or the mana of one kind of source, not both");
                }
            }
            Amount::ManaColors(who) => self.player_amount("ManaColors", who),
            Amount::ManaInPool(who) => self.player_amount("ManaInPool", who),
            Amount::ManaInPoolOf { who, .. } => self.player_amount("ManaInPoolOf", who),
            Amount::R119SpentOnTriggering(of) => {
                self.uses("Amount", "R119SpentOnTriggering");
                if of.is_empty() {
                    self.problem("`R119SpentOnTriggering` names the types of mana it counts");
                }
            }
            Amount::MostCommon { of, .. } => self.w2c_selector_amount("MostCommon", of),
            Amount::Doors(of) => self.w2c_selector_amount("Doors", of),
            Amount::CountOf { of, filter } => {
                self.uses("Amount", "CountOf");
                self.at("of", |w| w.reference(of, Kind::Either));
                self.at("filter", |w| w.selector(filter));
            }
            Amount::Random { min, max } => self.random_amount(*min, *max),
            // Checked by `amount` before it reaches here; listed so a new variant must be placed.
            Amount::Fixed(_)
            | Amount::Chosen
            | Amount::ChosenAs(_)
            | Amount::X
            | Amount::Count(_)
            | Amount::Stat { .. }
            | Amount::Life(_)
            | Amount::CommanderCasts(_)
            | Amount::CastsFromCommand(_)
            | Amount::Counters { .. }
            | Amount::AnyCounters(_)
            | Amount::Sum(_)
            | Amount::Product(_)
            | Amount::Quotient { .. }
            | Amount::Difference(..)
            | Amount::Times { .. }
            | Amount::TwoToThe(_)
            | Amount::AtMost { .. }
            | Amount::Half { .. }
            | Amount::Divided
            | Amount::EvenShare(_)
            | Amount::TargetCount(_)
            | Amount::Devotion(_)
            | Amount::Greatest { .. }
            | Amount::GreatestCast { .. }
            | Amount::Total { .. }
            | Amount::Distinct { .. }
            | Amount::CardTypes(_)
            | Amount::R6702CardTypesOf(_)
            | Amount::Players(_)
            | Amount::LowestLife(_)
            | Amount::HighestLife(_)
            | Amount::LowestHand(_)
            | Amount::LifeLostThisWay
            | Amount::R6702FlipStakes
            | Amount::DamageDealtThisWay
            | Amount::Destroyed(_)
            | Amount::CleDied(_)
            | Amount::Exiled(_)
            | Amount::PhasedOut(_)
            | Amount::Kicks
            | Amount::Promised
            | Amount::ResolvedThisTurn
            | Amount::ActivatedThisTurn
            | Amount::Devoured
            | Amount::R6500DevouredMatching(_)
            | Amount::RemovedThisWay(_)
            | Amount::Bound(_)
            | Amount::PermanentsGraved
            | Amount::Tallied { .. }
            | Amount::Triggering
            | Amount::DieResult(_) => {}
        }
    }

    /// A random number: its bounds must be in order.
    fn random_amount(&mut self, min: i32, max: i32) {
        self.uses("Amount", "Random");
        if min > max {
            self.problem(format!("the minimum {min} is above the maximum {max}"));
        }
    }

    /// An amount that counts over the objects a selector names.
    fn w2c_selector_amount(&mut self, tag: &str, of: &Selector) {
        self.uses("Amount", tag);
        self.selector(of);
    }

    /// The amount of the event, which only a triggered ability has.
    fn c11e_triggering(&mut self) {
        self.uses("Amount", "Triggering");
        if !self.scope.in_trigger {
            self.problem("`Triggering` is only valid in a triggered ability");
        }
    }

    fn bounds(&mut self, bounds: &Bounds) {
        if let (Some(min), Some(Amount::Fixed(max))) = (bounds.fixed_min(), &bounds.max)
            && i64::from(min) > i64::from(*max)
        {
            self.problem(format!("the minimum {min} is above the maximum {max}"));
        }
        self.at("min", |w| w.amount(&bounds.min));
        if let Some(max) = &bounds.max {
            self.at("max", |w| w.amount(max));
        }
    }

    /// `Performed`: "if you do" of the effect just before its `If`.
    fn performed(&mut self) {
        self.uses("Condition", "Performed");
        // The engine knows whether a `May` was accepted, whether a `CastFromZone` cast or played the card and whether a `Sacrifice`, an `Exile`, a `Move` or a `RemoveCounters` took something and a `PutCounters` put one; any other effect before it waits.
        if !self.after_may {
            self.uses("Condition", "Performed.Other");
        }
        if self.after != After::Condition {
            self.problem(
                "`Performed` is the condition of an `If` that follows the effect it asks about",
            );
        }
    }

    /// "as you cast this spell": the condition it asks as the spell is cast.
    fn as_cast(&mut self, inner: &Condition) {
        self.uses("Condition", "AsCast");
        self.at("inner", |w| w.condition(inner));
    }

    /// A condition judged on the spell as it is announced, or the targets it reads.
    fn r401_on_cast(&mut self, condition: &Condition) {
        match condition {
            Condition::R401OnCast(inner) => {
                self.uses("Condition", "R401OnCast");
                // Judged with what the spell announces, so its X is the X it is cast with.
                let x_now = std::mem::replace(&mut self.x_now, true);
                self.at("R401OnCast", |w| w.condition(inner));
                self.x_now = x_now;
            }
            Condition::R401Targets(what) => {
                self.uses("Condition", "R401Targets");
                self.at("R401Targets", |w| w.selector(what));
            }
            _ => {}
        }
    }

    /// A condition on a kicker or an additional cost the card itself has to offer.
    fn paid_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::Kicked => {
                self.uses("Condition", "Kicked");
                if !self.has_kicker {
                    self.problem("`Kicked` needs a Kicker or Multikicker keyword on the card");
                }
            }
            Condition::KickedWith(cost) => {
                self.uses("Condition", "KickedWith");
                if !self.kickers.contains(cost) {
                    self.problem("`KickedWith` needs a Kicker keyword with that cost on the card");
                }
            }
            Condition::AdditionalCostPaid => {
                self.uses("Condition", "AdditionalCostPaid");
                if !self.has_additional_cost {
                    self.problem(
                        "`AdditionalCostPaid` needs an `AdditionalCost` ability on the card",
                    );
                }
            }
            _ => {}
        }
    }

    fn condition(&mut self, condition: &Condition) {
        match condition {
            Condition::Not(inner) => self.at("Not", |w| w.condition(inner)),
            Condition::All(list) | Condition::Any(list) => {
                if list.is_empty() {
                    self.problem("needs at least one condition");
                }
                for (i, inner) in list.iter().enumerate() {
                    self.at(format!("[{i}]"), |w| w.condition(inner));
                }
            }
            Condition::Compare { left, right, .. } => {
                self.at("left", |w| w.amount(left));
                self.at("right", |w| w.amount(right));
            }
            Condition::AtTrigger(inner) => self.at("inner", |w| w.condition(inner)),
            Condition::Matches { subject, selector }
            | Condition::CountOf {
                subject, selector, ..
            } => {
                self.at("subject", |w| w.reference(subject, Kind::Object));
                self.at("selector", |w| w.selector(selector));
            }
            _ => self.leaf_condition(condition),
        }
    }

    /// The conditions that name no condition inside them: each notes its use and checks the references it holds.
    #[allow(clippy::too_many_lines)]
    fn leaf_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::Kicked | Condition::KickedWith(_) | Condition::AdditionalCostPaid => {
                self.paid_condition(condition);
            }
            Condition::CastWith(way) => {
                self.uses("Condition", "CastWith");
                if *way == CastWay::Alternative && !self.czh_has_alternative {
                    self.problem(
                        "`CastWith` `Alternative` needs an `AltCast` of that way on the card",
                    );
                }
            }
            Condition::R7018WouldDestroy { spell, what } => {
                self.uses("Condition", "R7018WouldDestroy");
                self.at("spell", |w| w.reference(spell, Kind::Object));
                self.at("what", |w| w.selector(what));
            }
            Condition::R112CastByOwnAbility => self.uses("Condition", "R112CastByOwnAbility"),
            Condition::R113SpentFromTriggering { .. } => {
                self.uses("Condition", "R113SpentFromTriggering");
            }
            Condition::CastOffSorceryTiming => self.uses("Condition", "CastOffSorceryTiming"),
            Condition::AsCast(inner) => self.as_cast(inner),
            Condition::R401OnCast(_) | Condition::R401Targets(_) => self.r401_on_cast(condition),
            Condition::ManaSpent(_) => self.uses("Condition", "ManaSpent"),
            Condition::ExtraTurn => self.uses("Condition", "ExtraTurn"),
            Condition::StartingPlayer(who) => {
                self.uses("Condition", "StartingPlayer");
                self.at("StartingPlayer", |w| w.reference(who, Kind::Player));
            }
            Condition::PaidToIgnoreBy(who) => {
                self.uses("Condition", "PaidToIgnoreBy");
                self.at("PaidToIgnoreBy", |w| w.reference(who, Kind::Player));
            }
            Condition::Among(who) => {
                self.uses("Condition", "Among");
                self.at("Among", |w| w.reference(who, Kind::Player));
            }
            Condition::ChosenWord { name, .. } => {
                self.uses("Condition", "ChosenWord");
                self.chosen_as(name);
            }
            Condition::EnteredAs(_) => self.uses("Condition", "EnteredAs"),
            Condition::Performed => self.performed(),
            Condition::CompletedDungeon(who) => self.player_condition("CompletedDungeon", who),
            Condition::Monarch(who) => self.player_condition("Monarch", who),
            Condition::R118BegunExtraTurn(who) => self.player_condition("R118BegunExtraTurn", who),
            Condition::R119StartingDeck { .. } | Condition::R119ShareCardType(_) => {
                self.r119_condition(condition);
            }
            Condition::Initiative(who) => self.player_condition("Initiative", who),
            Condition::MonarchAtTurnStart(who) => self.player_condition("MonarchAtTurnStart", who),
            Condition::AttackedYouLastTurn(who) => {
                self.player_condition("AttackedYouLastTurn", who);
            }
            Condition::CitysBlessing(who) => self.player_condition("CitysBlessing", who),
            Condition::EnduringStory(who) => self.player_condition("EnduringStory", who),
            Condition::VotedAs { with, .. } => self.player_condition("VotedAs", with),
            Condition::CombatDamagedSinceLastTurn(who) => {
                self.player_condition("CombatDamagedSinceLastTurn", who);
            }
            Condition::MaxSpeed(who) => self.player_condition("MaxSpeed", who),
            Condition::IsDay => self.uses("Condition", "IsDay"),
            Condition::IsNight => self.uses("Condition", "IsNight"),
            Condition::Step(_) => self.uses("Condition", "Step"),
            Condition::BeforeAttackers => self.uses("Condition", "BeforeAttackers"),
            Condition::Cle2BeforeCombatDamage => self.uses("Condition", "Cle2BeforeCombatDamage"),
            Condition::AfterBlockers => self.uses("Condition", "AfterBlockers"),
            Condition::InCombat => self.uses("Condition", "InCombat"),
            Condition::FirstCombat => self.uses("Condition", "FirstCombat"),
            Condition::FirstStep => self.uses("Condition", "FirstStep"),
            Condition::Drafted(_) => self.uses("Condition", "Drafted"),
            Condition::DamagedThisGameBy { .. }
            | Condition::Exploited { .. }
            | Condition::AttackedThisTurnBy { .. }
            | Condition::R123AttackedThisTurn(_) => self.history_condition(condition),
            Condition::RingTempted { .. }
            | Condition::FastestPlayer(_)
            | Condition::CompletedNamedDungeon { .. } => self.r5521_condition(condition),
            Condition::AttackedThisCombat(who) => self.player_condition("AttackedThisCombat", who),
            Condition::R111CastOrPutLastTurn
            | Condition::R111AttackedLastCombat(_)
            | Condition::R111DamagedThisTurnBy(_) => self.r111_condition(condition),
            Condition::R115MostCommonColor(among) => {
                self.uses("Condition", "R115MostCommonColor");
                self.at("R115MostCommonColor", |w| w.selector(among));
            }
            Condition::R117FirstSpellThisGame => self.uses("Condition", "R117FirstSpellThisGame"),
            Condition::SorceryTiming => self.uses("Condition", "SorceryTiming"),
            Condition::AfterCombat => self.uses("Condition", "AfterCombat"),
            Condition::TriggeringSticker(_) => self.uses("Condition", "TriggeringSticker"),
            Condition::NeitherDayNorNight => self.uses("Condition", "NeitherDayNorNight"),
            Condition::NewlyControlled(what) => {
                self.uses("Condition", "NewlyControlled");
                self.at("NewlyControlled", |w| w.reference(what, Kind::Object));
            }
            Condition::P158HadToAttack(what) => {
                self.uses("Condition", "P158HadToAttack");
                self.at("P158HadToAttack", |w| w.reference(what, Kind::Object));
            }
            Condition::Level { of, .. } => {
                self.uses("Condition", "Level");
                self.at("Level", |w| w.reference(of, Kind::Object));
            }
            Condition::Searched { who, .. } => {
                self.uses("Condition", "Searched");
                self.at("Searched", |w| w.reference(who, Kind::Player));
            }
            Condition::YourTurn
            | Condition::PaidToIgnore
            | Condition::Not(_)
            | Condition::All(_)
            | Condition::Any(_)
            | Condition::Compare { .. }
            | Condition::AtTrigger(_)
            | Condition::Matches { .. }
            | Condition::CountOf { .. } => {}
        }
    }

    /// A condition on what creatures did earlier: damage dealt this game, an exploit, an attack this turn.
    /// The r111-03 facts of a player's last turn, a creature's last combat and the damage dealt to "you" this turn.
    fn r111_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::R111CastOrPutLastTurn => self.uses("Condition", "R111CastOrPutLastTurn"),
            Condition::R111AttackedLastCombat(by) => {
                self.uses("Condition", "R111AttackedLastCombat");
                self.at("by", |w| w.reference(by, Kind::Object));
            }
            Condition::R111DamagedThisTurnBy(by) => {
                self.uses("Condition", "R111DamagedThisTurnBy");
                self.at("by", |w| w.selector(by));
            }
            _ => {}
        }
    }

    fn history_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::DamagedThisGameBy { by, .. } => {
                self.uses("Condition", "DamagedThisGameBy");
                self.at("by", |w| w.selector(by));
            }
            Condition::Exploited { by, what } => {
                self.uses("Condition", "Exploited");
                self.at("by", |w| w.reference(by, Kind::Object));
                self.at("what", |w| w.reference(what, Kind::Object));
            }
            Condition::AttackedThisTurnBy { player, by } => {
                self.player_condition("AttackedThisTurnBy", player);
                self.at("by", |w| w.selector(by));
            }
            Condition::R123AttackedThisTurn(who) => {
                self.player_condition("R123AttackedThisTurn", who);
            }
            _ => {}
        }
    }

    /// The effects of a payment: an `{X}` its mana announces is the X they read ("you may pay {X}{R}. If you do, it
    /// deals X damage"), whatever the mana cost of the card.
    fn c11f_paid_x(&mut self, cost: &Cost, paid: &[Effect]) {
        let (saved, saved_now) = (self.x_free, self.x_now);
        self.x_free |= announces_x(cost);
        // The resolution reads the X the payer announced (`Effect.Pay.X`), wherever the ability stands.
        self.x_now |= announces_x(cost);
        // "If you do, ... the discarded card's mana value": the steps read what the payment took (`Effect.Pay.Took`),
        // unless the ability's own cost took something, which `Paid` names first.
        let took = !self.pays_objects && picks(cost);
        if took && serde_json::to_string(paid).is_ok_and(|text| text.contains("\"Paid\"")) {
            self.uses("Effect", "Pay.Took");
        }
        self.pays_objects |= took;
        self.effect_list("paid", paid, false);
        self.pays_objects &= !took;
        (self.x_free, self.x_now) = (saved, saved_now);
    }

    /// The cost of an `Effect::Pay`: life, energy or damage of a counted amount ("pay that much life", "pay an amount of
    /// {E} equal to target nonland permanent's mana value", "have ~ deal that much damage to them") and a counted draw the controller
    /// makes ("you may draw cards equal to its power") are counted as the effect
    /// resolves (`Effect.Pay.Counted`), and so is a counted discard the controller pays ("you may discard your hand") or
    /// one only a condition counts ("discard two cards if you're the monarch"): the count is the controller's, so a
    /// count another payer would read differently ("unless its controller discards their hand") stays unpaid. Every other
    /// part is named as in any cost.
    fn c6_eg_paid_cost(&mut self, cost: &Cost, who: &Ref) {
        let counted: Vec<(usize, &Amount)> = cost
            .0
            .iter()
            .enumerate()
            .filter_map(|(i, item)| match item {
                CostItem::PayLife(amount)
                | CostItem::DamageToYou(amount)
                | CostItem::PayEnergy(amount)
                    if !is_fixed(item) && *amount != Amount::X =>
                {
                    Some((i, amount))
                }
                CostItem::Draw(amount) if !is_fixed(item) && *who == Ref::You => Some((i, amount)),
                CostItem::Discard { count, .. }
                    if !is_fixed(item)
                        && (*who == Ref::You
                            || r5g_fixed_by_condition(count)
                            || r283_counts_payers_own(count, who)) =>
                {
                    Some((i, count))
                }
                CostItem::ExileFromGraveyard { count, .. }
                    if !is_fixed(item) && r283_counts_payers_own(count, who) =>
                {
                    Some((i, count))
                }
                _ => None,
            })
            .collect();
        if counted.is_empty() {
            return self.cost(cost);
        }
        let mut fixed = cost.clone();
        for (i, _) in &counted {
            match &mut fixed.0[*i] {
                CostItem::Discard { count, .. }
                | CostItem::Draw(count)
                | CostItem::DamageToYou(count)
                | CostItem::PayEnergy(count)
                | CostItem::ExileFromGraveyard { count, .. } => {
                    *count = Amount::Fixed(1);
                }
                item => *item = CostItem::PayLife(Amount::Fixed(0)),
            }
        }
        self.cost(&fixed);
        self.uses("Effect", "Pay.Counted");
        for (i, amount) in counted {
            self.at(format!("[{i}]"), |w| w.amount(amount));
        }
    }

    // One arm for each part of a cost.
    #[allow(clippy::too_many_lines)]
    fn cost(&mut self, cost: &Cost) {
        for (i, item) in cost.0.iter().enumerate() {
            self.at(format!("[{i}]"), |w| {
                if !matches!(item, CostItem::OneOf(_)) {
                    w.uses("Cost", &tag_of(item));
                }
                // `{Q}` untaps the source of an activated ability; no other cost has one to untap.
                if matches!(item, CostItem::Untap) && !w.activated_cost {
                    w.uses("Cost", "Untap.Elsewhere");
                }
                // Only a payment during a resolution counts the amount; an announced cost does not.
                if matches!(item, CostItem::GenericOf(_)) && !w.r5511_resolving_cost {
                    w.uses("Cost", "GenericOf.Announced");
                }
                w.r400_counted(item);
                match item {
                    CostItem::PayLife(amount)
                    | CostItem::PayEnergy(amount)
                    | CostItem::Mill(amount)
                    | CostItem::Draw(amount)
                    | CostItem::DiscardRandom(amount)
                    | CostItem::DamageToYou(amount)
                    | CostItem::ExileTop(amount)
                    | CostItem::GenericOf(amount)
                    | CostItem::Blight(amount) => {
                        w.amount(amount);
                    }
                    CostItem::RemoveCounters { count, .. }
                    | CostItem::PutCounters { count, .. }
                    | CostItem::SpendCounters { count, .. } => {
                        w.at("count", |w| w.amount(count));
                    }
                    CostItem::RemoveCountersAmong { count, from, .. } => {
                        w.at("from", |w| w.selector(from));
                        w.at("count", |w| w.amount(count));
                    }
                    CostItem::Sacrifice { filter, count }
                    | CostItem::TapPermanents { filter, count }
                    | CostItem::ExileFromGraveyard { filter, count, .. }
                    | CostItem::R112ExileFromOneGraveyard { filter, count }
                    | CostItem::R113BottomFromOneGraveyard { filter, count }
                    | CostItem::ExileFromHand { filter, count }
                    | CostItem::UntapPermanents { filter, count }
                    | CostItem::RevealFromHand { filter, count }
                    | CostItem::AlikeFromHand { filter, count, .. }
                    | CostItem::Clread23TapAlike { filter, count, .. }
                    | CostItem::ReturnToHand { filter, count }
                    | CostItem::ExilePermanents { filter, count }
                    | CostItem::Behold { filter, count, .. }
                    | CostItem::ExiledToGraveyard { filter, count }
                    | CostItem::ToLibrary { filter, count, .. }
                    | CostItem::Craft { filter, count, .. } => {
                        w.at("filter", |w| w.selector(filter));
                        w.at("count", |w| w.amount(count));
                    }
                    CostItem::ExileSpell { filter } | CostItem::Lc4UnattachFrom { filter } => {
                        w.at("filter", |w| w.selector(filter));
                    }
                    CostItem::R6012ChooseOrExiled { filter, exiled } => {
                        w.at("filter", |w| w.selector(filter));
                        w.at("exiled", |w| w.selector(exiled));
                    }
                    CostItem::ExileTotalValue {
                        filter, symbols, ..
                    } => {
                        w.at("filter", |w| w.selector(filter));
                        if symbols.is_some() {
                            w.uses("Cost", "ExileTotalValue.Symbols");
                        }
                    }
                    CostItem::OneOf(costs) => w.alternatives(costs),
                    CostItem::Discard { count, filter } => {
                        w.at("count", |w| w.amount(count));
                        if let Some(filter) = filter {
                            w.at("filter", |w| w.selector(filter));
                        }
                    }
                    CostItem::TapPower { filter, .. }
                    | CostItem::R6702SacrificeUpTo { filter, .. }
                    | CostItem::R6702ExileTotalX { filter } => {
                        w.at("filter", |w| w.selector(filter));
                    }
                    CostItem::ManaCostOf(of) => {
                        w.at("ManaCostOf", |w| w.reference(of, Kind::Object));
                    }
                    CostItem::Changed { per, condition, .. } => {
                        w.at("per", |w| w.amount(per));
                        if let Some(condition) = condition {
                            w.at("condition", |w| w.condition(condition));
                        }
                    }
                    CostItem::Mana(_)
                    | CostItem::OwnManaCost
                    | CostItem::OwnManaValue
                    | CostItem::OwnManaCostLess(_)
                    | CostItem::Tap
                    | CostItem::Exert
                    | CostItem::Untap
                    | CostItem::SacrificeSelf
                    | CostItem::ExileSelf
                    | CostItem::DiscardSelf
                    | CostItem::R110RevealChosen
                    | CostItem::R110ControllerDraws(_)
                    | CostItem::Unattach
                    | CostItem::CollectEvidence(_)
                    | CostItem::R6702CollectEvidenceX
                    | CostItem::ExileCardTypes(_)
                    | CostItem::Waterbend(_)
                    | CostItem::CreaturesHelpPay(_)
                    | CostItem::OthersGainLife(_)
                    | CostItem::OpponentGainsLife(_)
                    | CostItem::GetPoison(_)
                    | CostItem::XColor(_)
                    | CostItem::R113XHybrid(..)
                    | CostItem::R112XOneEachColor
                    | CostItem::Forage => {}
                    CostItem::ChosenColorOnly => w.uses("Cost", "ChosenColorOnly"),
                    CostItem::XAtMost(most) => {
                        // The most X is read where an effect asks the payment and announces its X.
                        if w.r5523_spell_cap {
                            w.uses("Cost", "XAtMost.Spell");
                        } else if !w.r306_paying || !w.x_free {
                            w.uses("Cost", "XAtMost.Elsewhere");
                        }
                        w.at("XAtMost", |w| w.amount(most));
                    }
                    CostItem::XIs(amount) => {
                        w.uses("Cost", "XIs");
                        w.at("XIs", |w| w.amount(amount));
                    }
                    CostItem::R121XIsPerOpponent(filter) => {
                        w.uses("Cost", "R121XIsPerOpponent");
                        w.at("R121XIsPerOpponent", |w| w.selector(filter));
                    }
                    CostItem::R114RollDie(sides) => {
                        if *sides < 2 {
                            w.problem("a die has at least two sides");
                        }
                        if cost.has_x() {
                            w.problem("a die rolled as a cost is the X of a cost with no {X}");
                        }
                        w.uses("Cost", "R114RollDie");
                    }
                    CostItem::R110ChooseNumber { least, most } => {
                        if least > most {
                            w.problem("the least number chosen is greater than the greatest");
                        }
                        w.uses("Cost", "R110ChooseNumber");
                    }
                    CostItem::R110Choose(kind) => {
                        if *kind != crate::trigger::EntersChoice::CreatureType {
                            w.problem("only a creature type is chosen as a spell is cast");
                        }
                        w.uses("Cost", "R110Choose");
                    }
                    CostItem::XAtLeast(least) => {
                        if *least == 0 {
                            w.problem("an X of at least 0 is any X");
                        }
                        // The least X is announced for an activated ability, and where an effect asks the payment and
                        // announces its X ("you may pay one or more {E}").
                        if w.r115_least_way {
                            w.uses("Cost", "XAtLeast.Way");
                        } else if w.r5523_spell_cap {
                            // "X can't be 0." of a spell: the least X of every cast of it.
                            w.uses("Cost", "XAtLeast.Spell");
                        } else if !w.activated_cost && (!w.r306_paying || !w.x_free) {
                            w.uses("Cost", "XAtLeast.Elsewhere");
                        }
                    }
                }
            });
        }
    }

    /// A choice between costs: the caster pays one, which a required additional cost of a spell and the cost of an
    /// activated ability ask (`r115_cost_choice`), and a payment an effect asks. Each cost is a
    /// plain cost of at least one part.
    fn alternatives(&mut self, costs: &[Cost]) {
        let tag = if self.choosing {
            "OneOf"
        } else if self.r281_paying {
            "OneOf.Pay"
        } else if self.activated_cost {
            "OneOf.Activated"
        } else {
            "OneOf.Elsewhere"
        };
        self.uses("Cost", tag);
        let plain = |cost: &Cost| {
            !cost.0.is_empty() && !cost.0.iter().any(|item| matches!(item, CostItem::OneOf(_)))
        };
        if costs.len() < 2 || !costs.iter().all(plain) {
            self.problem(
                "a choice between costs has two or more costs of at least one part, none a choice itself",
            );
        }
        for (i, cost) in costs.iter().enumerate() {
            self.at(format!("[{i}]"), |w| w.cost(cost));
        }
    }

    /// An additional cost is paid by the caster as the spell is announced, never by the spell itself. The announcement
    /// pays the parts of a required one (life, picked objects) and its mana, but not an `{X}` of mana.
    fn additional_cost(&mut self, cost: &Cost, required: bool) {
        let x_mana = cost
            .0
            .iter()
            .any(|item| matches!(item, CostItem::Mana(mana) if mana.has_x()));
        if required && x_mana {
            self.uses("Ability", "AdditionalCost.Required.Mana.X");
        }
        // The X a required cost counts is the one the caster announces as the spell is cast.
        // An optional sacrifice by the X ("you may sacrifice a creature with power X", casualty X) announces its X with
        // the pick when it is chosen; not chosen, X is 0.
        let sacrifices_by_x = !cost.0.is_empty()
            && cost
                .0
                .iter()
                .all(|item| matches!(item, CostItem::Sacrifice { filter, count } if *count == Amount::one() && filter.r301_reads_x()));
        let picks_by_x = !required && sacrifices_by_x;
        if picks_by_x {
            self.uses("Ability", "R116AdditionalCost.PicksByX");
        }
        // A required sacrifice by the X ("sacrifice an artifact or creature with mana value X") announces X with the
        // cast (CR 601.2b) and picks by it.
        let picks_by_x = if required && sacrifices_by_x {
            self.uses("Ability", "R118AdditionalCost.Required.PicksByX");
            true
        } else {
            picks_by_x
        };
        let saved = std::mem::replace(&mut self.x_now, (required && cost.has_x()) || picks_by_x);
        let choosing = std::mem::replace(&mut self.choosing, required);
        let capping = std::mem::replace(&mut self.r5523_spell_cap, required && self.nested == 0);
        if cost.0.len() > 1 && cost.0.iter().any(|item| matches!(item, CostItem::OneOf(_))) {
            self.problem("a choice between costs is the only part of an additional cost");
        }
        // An X the text defines may read the spell's targets ("where X is the total mana value of the permanents this
        // spell targets"): the parts that take it are picked once they are chosen (CR 601.2c, 601.2h).
        let reads_targets = required
            && self.nested == 0
            && cost.0.iter().any(|item| matches!(item, CostItem::XIs(_)));
        let outer_scope = reads_targets.then(|| {
            let specs = self.spell_targets.clone();
            std::mem::replace(&mut self.scope, Scope::new(&specs, false))
        });
        self.at("cost", |w| w.cost(cost));
        if let Some(outer) = outer_scope {
            self.scope = outer;
        }
        self.r5523_spell_cap = capping;
        self.choosing = choosing;
        self.x_now = saved;
        let by_the_source = cost.0.iter().any(|item| {
            matches!(
                item,
                CostItem::Tap
                    | CostItem::Untap
                    | CostItem::SacrificeSelf
                    | CostItem::ExileSelf
                    | CostItem::DiscardSelf
                    | CostItem::RemoveCounters { .. }
                    | CostItem::PutCounters { .. }
                    | CostItem::Exert
            )
        });
        if by_the_source {
            self.problem("an additional cost is paid by the caster, not by the spell itself");
        }
        self.parts_a_spell_cost_does_not_pay("Ability", "AdditionalCost", cost, required);
    }

    /// A cast in place of the mana cost: its condition, read with no targets, and the cost paid instead, if any.
    fn w14c_free_cast(&mut self, condition: Option<&Condition>, cost: Option<&Cost>) {
        self.scope = Scope::new(&[], false);
        if let Some(condition) = condition {
            self.at("condition", |w| w.condition(condition));
        }
        if let Some(cost) = cost {
            self.w14c_alternative_cost(cost);
        }
    }

    /// An alternative cost of the table: the cast of `w14c_free_cast`, from a zone a card can be cast from, by a way that replaces the mana cost.
    fn alt_cast(&mut self, ability: &Ability) {
        let Ability::AltCast {
            way,
            condition,
            cost,
            from,
            ..
        } = ability
        else {
            return;
        };
        self.r301_alt_x = true;
        self.w14c_free_cast(condition.as_ref(), cost.as_ref());
        self.r301_alt_x = false;
        if matches!(from, ZoneKind::Battlefield | ZoneKind::Stack) {
            self.problem(
                "a card is cast from a hand, a library, a graveyard, exile or the command zone",
            );
        }
        if !way.replaces_cost() {
            self.problem("this way adds a cost to the mana cost; an alternative cost replaces it");
        }
    }

    /// "Cast this spell only ...": the condition is judged for the caster as the spell is announced.
    fn w17c_cast_only(&mut self, condition: &Condition) {
        self.uses("Ability", "CastOnly");
        self.scope = Scope::new(&[], false);
        self.at("condition", |w| w.condition(condition));
    }

    /// The cost a spell is cast for in place of its mana cost: paid by the caster as the spell is announced, so it holds
    /// no X and nothing the spell itself would pay (a tap, a sacrifice of itself).
    fn w14c_alternative_cost(&mut self, cost: &Cost) {
        // A card picked for the cost may be chosen by the X the spell announces ("Exile a red card with mana value X from
        // your hand"): the cast asks X first.
        let reads_x = cost
            .0
            .iter()
            .any(|item| r301_pick_filter(item).is_some_and(Selector::r301_reads_x));
        let held = self.x_now;
        self.x_now |= reads_x;
        let alternative = std::mem::replace(&mut self.r400_alternative, true);
        self.at("cost", |w| w.cost(cost));
        self.r400_alternative = alternative;
        self.x_now = held;
        if reads_x {
            self.uses("Cost", "Pick.FilterX");
        }
        if cost.0.is_empty() {
            self.problem("an alternative cost names what is paid; leave it out for a free cast");
        }
        // A keyword's alternative cost may hold an `{X}` ("Surge {X}{R}", "Warp {X}{G}"), announced with the cast.
        if cost.has_x() && self.r301_alt_x {
            self.uses("Ability", "AltCast.X");
        } else if cost.has_x() {
            self.problem("an alternative cost has no X");
        }
        let by_the_source = cost.0.iter().any(|item| {
            matches!(
                item,
                CostItem::Tap
                    | CostItem::Untap
                    | CostItem::SacrificeSelf
                    | CostItem::ExileSelf
                    | CostItem::DiscardSelf
                    | CostItem::OneOf(_)
            )
        });
        if by_the_source {
            self.problem("an alternative cost is paid by the caster with no choice and not by the spell itself");
        }
        self.parts_a_spell_cost_does_not_pay("Ability", "FreeCast.Cost", cost, false);
    }

    /// A cost and the selector `field` names, the parts of a keyword that adds an ability.
    fn cost_and(&mut self, field: &str, cost: &Cost, selector: &Selector) {
        self.at("cost", |w| w.cost(cost));
        self.at(field, |w| w.selector(selector));
    }

    /// A permission to cast: its players, cards, objects named, the zone and the costs it adds.
    fn cast_permission(&mut self, permission: &CastPermission) {
        self.at("who", |w| w.reference(&permission.who, Kind::Player));
        self.at("what", |w| w.selector(&permission.what));
        if let Some(only) = &permission.only {
            self.at("only", |w| w.reference(only, Kind::Object));
        }
        if let Some(cost) = &permission.additional {
            self.at("additional", |w| w.permission_cost(cost));
        }
        if let Some(cost) = &permission.rather {
            if permission.free {
                self.problem("a cast for another cost is not free");
            }
            self.at("rather", |w| w.rather_cost(cost));
        }
        if let Some(when) = &permission.when {
            self.at("when", |w| w.condition(when));
        }
        if permission.from.is_none() && !permission.any_cast && !permission.spend_as.is_normal() {
            self.at("spend_as", |w| {
                w.problem(
                    "how mana is spent on casts a player may make anyway is the rule `SpendManaAs`",
                );
            });
        }
        // A permission that names neither a zone nor its cards would open every zone its player reaches.
        if permission.from.is_none()
            && permission.only.is_none()
            && !permission.any_cast
            && (permission.free || permission.rather.is_some())
        {
            self.problem(
                "a free cast or another cost names the zone or the cards, or is `any_cast` for the casts a player may make anyway",
            );
        }
        if let Some(limit) = permission.limit {
            self.uses("CastPermission", "limit");
            if limit == 0 {
                self.at("limit", |w| {
                    w.problem("a limit counts one or more casts");
                });
            }
        }
        if permission.any_turn {
            if !permission.once {
                self.problem(
                    "only a permission that works once each turn works on any player's turn",
                );
            }
            self.uses("MayCast", "AnyTurn");
        }
        for rider in &permission.riders {
            let tag = match rider {
                crate::modify::CastRider::EntersTapped => "EntersTapped",
                crate::modify::CastRider::LandEntersTapped => {
                    if !permission.play {
                        self.problem("only a permission to play cards lets a land be played");
                    }
                    "LandEntersTapped"
                }
                crate::modify::CastRider::EntersWithCounter(_) => "EntersWithCounter",
                crate::modify::CastRider::GainsThisTurn(_) => "GainsThisTurn",
                crate::modify::CastRider::AlsoSubtype(_) => "AlsoSubtype",
                crate::modify::CastRider::ExiledInstead => "ExiledInstead",
                crate::modify::CastRider::BottomedInstead => "BottomedInstead",
                crate::modify::CastRider::R6103EquipmentGains(_) => "R6103EquipmentGains",
                crate::modify::CastRider::Gains(_) => "Gains",
            };
            self.uses("CastRider", tag);
        }
        if matches!(
            permission.from,
            Some(ZoneKind::Battlefield | ZoneKind::Stack)
        ) {
            self.at("from", |w| {
                w.problem(
                    "a card is cast from a hand, a library, a graveyard, exile or the command zone",
                );
            });
        }
    }

    /// A cost modifier, with the targets an ability cost change waits for: a selector, on the change of activated abilities
    /// only.
    fn e14e_cost_modifier(&mut self, modifier: &Ability) {
        let Ability::CostModifier {
            applies_to,
            mana,
            per,
            condition,
            targeting,
            activating,
            by,
            change,
            life,
            ..
        } = modifier
        else {
            return;
        };
        self.cost_modifier(applies_to, mana, per, condition.as_ref());
        // A change of the cost of a kind read off the limits of an ability, or of a buyback cost (r55-06).
        let kind = match activating {
            Some(crate::ability::ActivationKind::Exhaust) => Some("Exhaust"),
            Some(crate::ability::ActivationKind::Boast) => Some("Boast"),
            Some(crate::ability::ActivationKind::Buyback) => Some("Buyback"),
            _ => None,
        };
        if let Some(kind) = kind {
            self.uses("CostModifier", kind);
        }
        if *change == crate::ability::CostChange::R122ReduceOrGeneric {
            if activating.is_some() || targeting.is_some() {
                self.problem(
                    "a reduction of a color or else generic mana changes the cost of spells only",
                );
            }
            self.uses("CostModifier", "R122ReduceOrGeneric");
        }
        if *change == crate::ability::CostChange::ReduceColored {
            if activating.is_some() || targeting.is_some() {
                self.problem("a reduction of colored mana alone changes the cost of spells only");
            }
            let colored = |symbol: &mtg_core::mana::ManaSymbol| {
                matches!(symbol, mtg_core::mana::ManaSymbol::Colored(_))
            };
            if mana.has_x() || !mana.rest().symbols().iter().all(colored) {
                self.problem("a reduction of colored mana alone names colored symbols only");
            }
            self.uses("CostModifier", "ReduceColored");
        }
        // "Mana abilities of this land cost an additional 1 life to activate.": life on mana abilities, with no mana.
        let mana_life = *activating == Some(crate::ability::ActivationKind::Mana)
            && !mana.has_x()
            && mana.rest().symbols().is_empty();
        if *life > 0
            && (*change != crate::ability::CostChange::Increase
                || activating.is_some() && !mana_life)
        {
            self.problem(
                "life is added only to the cost of spells or of mana abilities, by an increase",
            );
        }
        if *life > 0 && mana_life {
            self.uses("CostModifier", "ManaLife");
        }
        if let Some(by) = by {
            if activating.is_none() {
                self.problem("who casts a spell is read in what the change applies to");
            }
            self.uses("CostModifier", "By");
            self.at("by", |w| w.reference(by, Kind::Player));
        }
        let Some(targeting) = targeting else {
            return;
        };
        if activating.is_none() {
            self.problem("a spell's targets are read with Targeting in what it applies to");
        }
        self.at("targeting", |w| w.selector(targeting));
    }

    /// The name of a counted part of a cost: a part that takes all of a kind (only the caster of a spell pays all of a
    /// kind with nothing to choose; an effect's payer may be another player), or a count the engine may not pay there.
    fn r400_counted(&mut self, item: &CostItem) {
        if let Some(whole) = r303c_whole(item)
            .filter(|_| (self.choosing || self.r400_alternative) && !self.activated_cost)
        {
            self.uses("Cost", whole);
        } else if !is_fixed(item) {
            // A spell's required additional cost is counted as the cast is announced (r55-06).
            let activated = match (self.activated_cost, self.rather_cost, self.choosing) {
                (true, _, _) => ".Activated",
                (false, true, _) => ".Rather",
                (false, false, true) => ".Required",
                (false, false, false) => "",
            };
            self.uses("Cost", &format!("{}.Counted{activated}", tag_of(item)));
        }
    }

    /// What a cast pays rather than the mana cost: a permission cost whose counted amounts the engine counts for the card.
    fn rather_cost(&mut self, cost: &Cost) {
        let was = std::mem::replace(&mut self.rather_cost, true);
        self.permission_cost(cost);
        self.rather_cost = was;
    }

    /// What a cast permission adds to or pays instead of the cost of a cast through it: paid by the caster as the spell is
    /// announced, so it names a part, holds no X and nothing the spell itself would pay.
    fn permission_cost(&mut self, cost: &Cost) {
        self.cost(cost);
        if cost.0.is_empty() {
            self.problem("an additional cost of a cast permission names what is paid");
        }
        if cost.has_x() {
            self.problem("an additional cost of a cast permission has no X");
        }
        if cost.0.iter().any(|item| {
            matches!(
                item,
                CostItem::Tap
                    | CostItem::Untap
                    | CostItem::SacrificeSelf
                    | CostItem::ExileSelf
                    | CostItem::DiscardSelf
                    | CostItem::OneOf(_)
            )
        }) {
            self.problem(
                "an additional cost of a cast permission is paid by the caster with no choice and not by the spell itself",
            );
        }
        self.parts_a_spell_cost_does_not_pay("MayCast", "Cost", cost, false);
    }

    /// The parts of the cost of a keyword of a spell (kicker, buyback, entwine, flashback, evoke, madness) that the
    /// announcement of the spell does not pay: counters removed from the source, which a card in a hand or a graveyard
    /// has none of, and an amount that is the X announced, which the cost of a spell does not count. They are named
    /// `<kind>.<prefix>.<part>`. The announcement asks for the X of a required additional cost (`x_paid`).
    fn parts_a_spell_cost_does_not_pay(
        &mut self,
        kind: &str,
        prefix: &str,
        cost: &Cost,
        x_paid: bool,
    ) {
        for item in &cost.0 {
            if matches!(item, CostItem::RemoveCounters { .. }) {
                self.uses(kind, &format!("{prefix}.{}", tag_of(item)));
            } else if amount_is_x(item) && !x_paid {
                self.uses(kind, &format!("{prefix}.{}.X", tag_of(item)));
            }
        }
    }

    /// The parts of a cost that an ability pays as it is announced (life, counters, a pick of permanents or cards) are not
    /// paid in a payment an effect asks for or in the cost of a keyword that is not an ability: they are named
    /// `<kind>.<prefix>.<part>` so the card waits for an engine that pays them there.
    fn parts_that_need_an_announcement(&mut self, kind: &str, prefix: &str, cost: &Cost) {
        for item in &cost.0 {
            if matches!(
                item,
                CostItem::PayLife(_)
                    | CostItem::Mill(_)
                    | CostItem::Draw(_)
                    | CostItem::DiscardRandom(_)
                    | CostItem::SpendCounters { .. }
                    | CostItem::RemoveCounters { .. }
                    | CostItem::Sacrifice { .. }
                    | CostItem::Discard { .. }
                    | CostItem::ExileFromGraveyard { .. }
                    | CostItem::ExileFromHand { .. }
                    | CostItem::RevealFromHand { .. }
                    | CostItem::AlikeFromHand { .. }
                    | CostItem::TapPermanents { .. }
                    | CostItem::Clread23TapAlike { .. }
                    | CostItem::TapPower { .. }
                    | CostItem::ReturnToHand { .. }
                    | CostItem::ExilePermanents { .. }
                    | CostItem::ExileSpell { .. }
                    | CostItem::DamageToYou(_)
                    | CostItem::Unattach
                    | CostItem::ExileTop(_)
                    | CostItem::CollectEvidence(_)
                    | CostItem::ExileCardTypes(_)
                    | CostItem::ExileTotalValue { .. }
                    | CostItem::Blight(_)
                    | CostItem::Behold { .. }
                    | CostItem::ExiledToGraveyard { .. }
                    | CostItem::ToLibrary { .. }
                    | CostItem::Craft { .. }
                    | CostItem::Forage
                    | CostItem::Waterbend(_)
                    | CostItem::CreaturesHelpPay(_)
            ) {
                self.uses(kind, &format!("{prefix}.{}", tag_of(item)));
            }
        }
    }

    /// A payment an effect asks takes mana, life, counters, energy and picked objects. Losing the source (sacrificing,
    /// exiling or discarding it) is paid as part of an ability's cost; no effect asks a player to pay it yet, so a
    /// payment that asks for it names what is missing.
    fn payment_of_the_source(&mut self, cost: &Cost) {
        for (item, name) in [
            (CostItem::SacrificeSelf, "Pay.SacrificeSelf"),
            (CostItem::ExileSelf, "Pay.ExileSelf"),
            (CostItem::DiscardSelf, "Pay.DiscardSelf"),
        ] {
            if cost.0.contains(&item) {
                self.uses("Effect", name);
            }
        }
        // The payer announces the X of an `{X}` once they say yes; a part that counts X is not asked there.
        if has_x_mana(cost) {
            self.uses("Effect", "Pay.X");
        }
        // Energy of that count is paid once X is announced, and so are counters from among permanents; any other part is
        // not.
        if cost.0.iter().any(|item| {
            amount_is_x(item)
                && !matches!(item, CostItem::PayEnergy(_) | CostItem::PayLife(Amount::X))
                && !r4710_among_x(item)
        }) {
            self.uses("Effect", "Pay.X.Parts");
        }
        // Life of that count is paid once X is announced ("pay any amount of life").
        if cost
            .0
            .iter()
            .any(|item| matches!(item, CostItem::PayLife(Amount::X)))
        {
            self.uses("Effect", "Pay.X.Life");
        }
        if cost
            .0
            .iter()
            .any(|item| matches!(item, CostItem::PayEnergy(Amount::X)))
        {
            self.uses("Effect", "Pay.X.Energy");
        }
        // Counters removed from among permanents, as many as X ("remove any number of +1/+1 counters from among ...").
        if cost.0.iter().any(r4710_among_x) {
            self.uses("Effect", "Pay.X.Among");
        }
    }

    /// An ability is activated from the battlefield, a hand, a graveyard, exile, the command zone or the stack, and a cost
    /// that needs its source in a place is only paid from there: `{T}`, `{Q}` and sacrificing it on the battlefield,
    /// discarding it from a hand.
    fn activated_zone(&mut self, cost: &Cost, from: ZoneKind) {
        if from == ZoneKind::Library {
            self.problem(
                "an activated ability works from the battlefield, a hand, a graveyard, exile, the command zone or the stack",
            );
        }
        // "Any player may activate this ability but only if ~ is on the stack" (CR 113.6).
        if from == ZoneKind::Stack {
            self.uses("Ability", "R116ActivatedFromStack");
        }
        for item in &cost.0 {
            let (needs, place) = match item {
                CostItem::Tap
                | CostItem::Untap
                | CostItem::SacrificeSelf
                | CostItem::RemoveCounters { .. } => (ZoneKind::Battlefield, "the battlefield"),
                CostItem::DiscardSelf => (ZoneKind::Hand, "a hand"),
                _ => continue,
            };
            if from != needs {
                self.problem(format!("`{}` is paid from {place}", tag_of(item)));
            }
        }
    }

    fn backup(&mut self, count: u32, abilities: &[Ability]) {
        if count == 0 {
            self.problem("backup needs a number of at least 1");
        }
        // The abilities that follow the keyword are what the target gains.
        for ability in abilities {
            match ability {
                Ability::Keyword(granted) => {
                    self.granted.push(granted.clone());
                    self.keyword(granted);
                }
                other => self.granted(other),
            }
        }
    }

    /// A keyword macro: a name in the table, a number of at least 1, and the abilities it expands to.
    fn keyword_macro(&mut self, name: &str, amount: u32) {
        match crate::macros::keyword_abilities(name, amount) {
            _ if amount == 0 && crate::macros::takes_number(name) => {
                self.problem(format!("{name} needs a number of at least 1"));
            }
            None => self.problem(format!("`{name}` is not a keyword macro")),
            // The abilities have a scope of their own: a granted "bushido 1" leaves the targets of the ability that
            // grants it as used as they were.
            Some(abilities) => {
                let saved = std::mem::take(&mut self.scope);
                for ability in &abilities {
                    self.ability(ability);
                }
                self.scope = saved;
            }
        }
    }

    /// A macro keyword with X: the table names it with a number, and its expansion is walked as written.
    fn keyword_macro_x(&mut self, name: &str, x: &Amount) {
        let Some(abilities) = crate::macros::keyword_abilities_of(name, x) else {
            self.problem(format!("`{name}` is not a keyword macro with a number"));
            return;
        };
        let saved = std::mem::take(&mut self.scope);
        for ability in &abilities {
            self.ability(ability);
        }
        self.scope = saved;
    }

    /// A companion condition may only ask about the card itself, since the deck check reads it from the card alone.
    fn companion(&mut self, condition: &crate::companion::DeckCondition) {
        for pred in condition.unreadable() {
            self.problem(format!(
                "a companion condition reads the card alone, not `{pred}`"
            ));
        }
    }

    /// A keyword ability: the card's own, or the one a token or a granted ability has, which grants that keyword.
    fn keyword_ability(&mut self, keyword: &Keyword) {
        if self.nested > 0 {
            self.granted.push(keyword.clone());
        }
        self.keyword(keyword);
    }

    /// What an enchant ability may enchant.
    fn enchant(&mut self, selector: &Selector) {
        self.selector(selector);
        // An Aura is attached to a permanent or, enchanting a card in a graveyard, to a card there (Animate Dead); one
        // that enchants a card in another zone waits for the cards that do.
        let zones = selector.0.iter().filter_map(|pred| match pred {
            Pred::In(zone) if !zone.is_battlefield() => Some(*zone),
            _ => None,
        });
        for zone in zones {
            if zone == ZoneKind::Graveyard {
                self.uses("Keyword", "Enchant.Graveyard");
            } else {
                self.uses("Keyword", "Enchant.Elsewhere");
            }
        }
    }

    /// The keywords `keyword` leaves out.
    fn later_keyword(&mut self, keyword: &Keyword) {
        if let Keyword::Cleave { cost, spell } = keyword {
            self.cleave(cost, spell);
        }
    }

    /// Only mana is paid for a cleave cost; the cleaved spell is walked as the spell it is when cast that way.
    fn cleave(&mut self, cost: &Cost, spell: &Ability) {
        self.at("cost", |w| w.cost(cost));
        self.parts_that_need_an_announcement("Keyword", "Cost", cost);
        match spell {
            Ability::Spell { targets, effects } => {
                // A cleave cost with {X} gives the cleaved spell its X.
                let saved = std::mem::replace(&mut self.x_now, self.nested == 0);
                let free = self.x_free;
                self.x_free |= cost.has_x();
                self.at("spell", |w| w.body(targets, effects, false));
                self.x_now = saved;
                self.x_free = free;
            }
            _ => self.problem("the cleaved spell is a Spell ability"),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn keyword(&mut self, keyword: &Keyword) {
        self.uses("Keyword", &tag_of(keyword));
        match keyword {
            // Ward is an `Effect::Pay` of the player who targets: life counted as it resolves ("pay life equal to its
            // power") is paid as any counted life in an effect.
            // The cost is paid as the ward trigger resolves (CR 702.21a), so "{X}, where X is ..." is counted then.
            Keyword::Ward(cost) => {
                // A generic amount counted as the ward trigger resolves ("ward {X}, where X is ...") is paid then.
                let held = std::mem::replace(&mut self.r5511_resolving_cost, true);
                // "Ward—Discard a card or pay {2}": the payer chooses one cost as the payment resolves.
                self.r281_paying = matches!(cost.0.as_slice(), [CostItem::OneOf(_)]);
                self.at("cost", |w| w.c6_eg_paid_cost(cost, &Ref::Triggering));
                self.r281_paying = false;
                self.r5511_resolving_cost = held;
                self.payment_of_the_source(cost);
            }
            Keyword::CumulativeUpkeepActs { acts, payable } => {
                self.effect_list("acts", acts, false);
                if let Some(payable) = payable {
                    self.at("payable", |w| w.condition(payable));
                }
            }
            // Recover's trigger pays its cost through `Effect::Pay` by the card's owner, so a counted amount ("half
            // your life, rounded up") is counted as that payment resolves.
            Keyword::Recover(cost) => {
                self.at("cost", |w| w.c6_eg_paid_cost(cost, &Ref::You));
                self.payment_of_the_source(cost);
            }
            Keyword::Echo(cost) | Keyword::CumulativeUpkeep(cost) => {
                self.r5511_resolving_cost = true;
                self.at("cost", |w| w.cost(cost));
                self.r5511_resolving_cost = false;
                // Ward, echo, cumulative upkeep and recover ask the player for their cost through a payment.
                self.payment_of_the_source(cost);
            }
            // The cost of these is paid as the cost of an activated ability the keyword adds.
            Keyword::Equip(cost)
                if cost
                    .0
                    .iter()
                    .any(|item| matches!(item, CostItem::Changed { .. })) =>
            {
                // "This ability costs {X} less to activate, where X is the power of the creature it targets."
                let equipped = TargetSpec {
                    what: Targetable::Object(Selector(vec![Pred::Type(
                        mtg_core::card::CardType::Creature,
                    )])),
                    bounds: Bounds::default(),
                    divide: None,
                };
                let scope = std::mem::replace(&mut self.scope, Scope::new(&[equipped], false));
                let held = std::mem::replace(&mut self.activated_cost, true);
                self.at("cost", |w| w.cost(cost));
                self.activated_cost = held;
                self.scope = scope;
            }
            Keyword::Equip(cost)
            | Keyword::Fortify(cost)
            | Keyword::Reconfigure(cost)
            | Keyword::Cycling(cost)
            | Keyword::Unearth(cost)
            | Keyword::Embalm(cost)
            | Keyword::Eternalize(cost)
            | Keyword::Scavenge(cost)
            | Keyword::Transmute(cost)
            | Keyword::R110Transfigure(cost)
            | Keyword::Ninjutsu(cost)
            | Keyword::CommanderNinjutsu(cost)
            | Keyword::LevelUp(cost)
            | Keyword::Outlast(cost)
            | Keyword::AuraSwap(cost) => {
                let held = std::mem::replace(&mut self.activated_cost, true);
                self.at("cost", |w| w.cost(cost));
                self.activated_cost = held;
            }
            // "Kicker {X}. X can't be 0.": the X is announced once the spell is kicked, and the least X with it.
            Keyword::Kicker(cost) if cost.has_x() => {
                self.uses("Keyword", "Kicker.X");
                let held = (self.x_now, self.activated_cost);
                (self.x_now, self.activated_cost) = (true, true);
                self.at("cost", |w| w.cost(cost));
                (self.x_now, self.activated_cost) = held;
                self.parts_a_spell_cost_does_not_pay("Keyword", "Cost", cost, false);
            }
            // The cost of these is paid as the spell is announced: the mana, and the parts the engine pays there.
            Keyword::Kicker(cost)
            | Keyword::Squad(cost)
            | Keyword::Replicate(cost)
            | Keyword::Offspring(cost)
            | Keyword::Madness(cost)
            | Keyword::Miracle(cost)
            | Keyword::Buyback(cost)
            | Keyword::Entwine(cost)
            | Keyword::Evoke(cost)
            | Keyword::Escape(cost)
            | Keyword::Dash(cost)
            | Keyword::Bestow(cost)
            | Keyword::Blitz(cost)
            | Keyword::Prowl(cost)
            | Keyword::Mayhem(cost)
            | Keyword::Disturb(cost)
            | Keyword::MoreThanMeetsTheEye(cost)
            | Keyword::Emerge(cost)
            | Keyword::R6701EmergeFromArtifact(cost)
            | Keyword::Harmonize(cost)
            | Keyword::R116BeamMeUp(cost)
            | Keyword::Freerunning(cost)
            | Keyword::Spectacle(cost)
            | Keyword::Splice { cost, .. } => {
                let held = self.r379_alt_x;
                self.r379_alt_x = r379_replaces_cost(keyword);
                let least_held = std::mem::replace(
                    &mut self.r115_least_way,
                    matches!(
                        keyword,
                        Keyword::Flashback(_)
                            | Keyword::Escape(_)
                            | Keyword::Evoke(_)
                            | Keyword::Dash(_)
                            | Keyword::Blitz(_)
                            | Keyword::Spectacle(_)
                            | Keyword::Mayhem(_)
                    ),
                );
                self.at("cost", |w| w.cost(cost));
                self.r115_least_way = least_held;
                self.r379_alt_x = held;
                // A cost paid in place of the mana cost pays its counted parts at the X announced for the cast.
                let x_paid = r379_replaces_cost(keyword);
                self.parts_a_spell_cost_does_not_pay("Keyword", "Cost", cost, x_paid);
            }
            // A part of a flashback cost that counts X takes the X the spell announces ("Flashback—{R}{R}, Discard X
            // cards."), which the cast for that cost asks.
            Keyword::Flashback(cost) => {
                let held = self.x_now;
                self.x_now |= cost.0.iter().any(amount_is_x) && !has_x_mana(cost);
                let least_held = std::mem::replace(&mut self.r115_least_way, true);
                self.at("cost", |w| w.cost(cost));
                self.r115_least_way = least_held;
                self.x_now = held;
                self.parts_a_spell_cost_does_not_pay("Keyword", "Flashback.Cost", cost, false);
            }
            Keyword::Morph(cost) | Keyword::Megamorph(cost) | Keyword::Disguise(cost) => {
                self.turn_up_cost(cost);
            }
            // Suspend X: the X is announced as the card is suspended, and the least X with it.
            Keyword::Suspend { time: 0, cost } if cost.has_x() => {
                self.uses("Keyword", "Suspend.X");
                let held = (self.x_now, self.activated_cost);
                (self.x_now, self.activated_cost) = (true, true);
                self.at("cost", |w| w.cost(cost));
                (self.x_now, self.activated_cost) = held;
                self.parts_that_need_an_announcement("Keyword", "Cost", cost);
            }
            Keyword::Multikicker(cost)
            | Keyword::Overload(cost)
            | Keyword::Mutate(cost)
            | Keyword::Encore(cost)
            | Keyword::Foretell(cost)
            | Keyword::Plot(cost)
            | Keyword::Awaken { cost, .. }
            | Keyword::Prototype { cost, .. }
            | Keyword::Suspend { cost, .. } => {
                self.at("cost", |w| w.cost(cost));
                // Only mana is paid for these: a part that takes objects, life or counters is not.
                self.parts_that_need_an_announcement("Keyword", "Cost", cost);
            }
            // Only mana is paid for the cost; the cleaved spell is walked as the spell it is when cast that way.
            Keyword::Crew(0) | Keyword::CrewOnce(0) => {
                self.problem("crew needs a power of at least 1");
            }
            Keyword::Backup { count, abilities } => self.backup(*count, abilities),
            Keyword::Saddle(0) => self.problem("saddle needs a power of at least 1"),
            Keyword::Enchant(selector) => self.enchant(selector),
            Keyword::Protection(quality)
            | Keyword::HexproofFrom(quality)
            | Keyword::Landwalk(quality)
            | Keyword::BandsWithOther(quality)
            | Keyword::Offering(quality)
            | Keyword::Affinity(quality) => {
                self.selector(quality);
            }
            Keyword::ProtectionSparing { from, spares } => {
                self.selector(from);
                self.selector(spares);
            }
            // The cost is paid as the cost of the activated ability the keyword adds.
            Keyword::Typecycling { find, cost } => self.cost_and("find", cost, find),
            Keyword::EquipTo { to, cost } => self.cost_and("to", cost, to),
            Keyword::Toxic(0) => self.problem("toxic needs a number of at least 1"),
            Keyword::Casualty(0) => self.problem("casualty needs a power of at least 1"),
            Keyword::Hideaway(0) => self.problem("hideaway needs a number of at least 1"),
            Keyword::Ripple(0) => self.problem("ripple needs a number of at least 1"),
            Keyword::Devour { counters, of } => {
                if *counters == 0 {
                    self.uses("Keyword", "Devour.X");
                }
                self.at("of", |w| w.selector(of));
            }
            Keyword::Annihilator(count) => {
                if count.fixed() == Some(0) || matches!(count, Amount::Fixed(n) if *n < 0) {
                    self.problem("annihilator needs a number of at least 1");
                }
                if count.fixed().is_none() {
                    self.uses("Keyword", "Annihilator.Counted");
                    self.at("count", |w| w.amount(count));
                }
            }
            Keyword::Dredge(0) => self.problem("dredge needs a number of at least 1"),
            Keyword::Fabricate(0) => self.problem("fabricate needs a number of at least 1"),
            Keyword::Afterlife(0) => self.problem("afterlife needs a number of at least 1"),
            Keyword::Macro { name, amount } => self.keyword_macro(name, *amount),
            Keyword::MacroX { name, x } => self.keyword_macro_x(name, x),
            Keyword::Companion(condition) => self.companion(condition),
            Keyword::PartnerWith(name) => {
                self.names
                    .push((self.face, self.current_path(), name.clone()));
            }
            _ => self.later_keyword(keyword),
        }
    }

    #[allow(clippy::too_many_lines)] // one arm for each kind of modification
    fn modification(&mut self, modification: &Modification) {
        self.uses("Mod", &tag_of(modification));
        // A name the card's own effect gives ("named Fenric") is a name its other abilities may refer to.
        if let Modification::SetName(name) = modification {
            self.rmt7_token_names.insert(name.to_lowercase());
        }
        match modification {
            Modification::AddSubtype(subtype) => self.known_subtype(subtype),
            Modification::SetCreatureTypes(types)
            | Modification::Cle2SetArtifactTypes(types)
            | Modification::SetLandTypes(types) => {
                for subtype in types {
                    self.known_subtype(subtype);
                }
            }
            _ => {}
        }
        match modification {
            Modification::ModifyPT { power, toughness }
            | Modification::SetPT { power, toughness } => {
                self.at("power", |w| w.amount(power));
                self.at("toughness", |w| w.amount(toughness));
            }
            Modification::SetPower(value) | Modification::SetToughness(value) => {
                self.at("amount", |w| w.amount(value));
            }
            Modification::AddKeyword(keyword)
            | Modification::RemoveKeyword(keyword)
            | Modification::LockKeyword(keyword) => {
                if matches!(modification, Modification::AddKeyword(_)) {
                    self.granted.push(keyword.clone());
                }
                self.keyword(keyword);
            }
            Modification::SetController(who) | Modification::R6601CantAttackPlayers(who) => {
                self.reference(who, Kind::Player);
            }
            Modification::GainAbilitiesOf(from)
            | Modification::GainAbilitiesOfOnceEachTurn(from)
            | Modification::R111GainNonManaAbilitiesOf(from)
            | Modification::Ce7GainNonLoyaltyAbilitiesOf(from)
            | Modification::P160GainLoyaltyAbilitiesOf(from)
            | Modification::R6702GainActivatedAndTriggeredOf(from)
            | Modification::R114StickerAbilitiesOf(from)
            | Modification::SetCreatureTypesOf(from) => {
                self.reference(from, Kind::Object);
            }
            Modification::R707CopyOf { of, except } => {
                self.uses("Copy", "Static");
                if !self.scope.in_static {
                    self.problem("a copy effect of a resolving ability is `BecomeCopy`; `R707CopyOf` is a static ability's");
                }
                self.reference(of, Kind::Object);
                self.r6104_entering_copy_exceptions(except);
            }
            Modification::KeywordsOf { from, keywords } => {
                self.reference(from, Kind::Object);
                if keywords.is_empty() {
                    self.problem("a keyword copied from other objects names at least one keyword");
                }
                for keyword in keywords {
                    self.granted.push(keyword.clone());
                    self.keyword(keyword);
                }
            }
            Modification::GrantAbility(granted) => self.granted(granted),
            Modification::CantBeBlockedBy(selector) | Modification::CanBlockOnly(selector) => {
                self.selector(selector);
            }
            Modification::BlocksAdditionalPer(per) => self.at("per", |w| w.amount(per)),
            Modification::R6601KeywordX { keyword, count } => {
                // The keyword's own number is a placeholder: it is judged as the smallest number it takes.
                match keyword.r6601_numbered(1) {
                    Some(numbered) => self.keyword(&numbered),
                    None => self.problem("only a keyword with a number takes a counted number"),
                }
                self.at("count", |w| w.amount(count));
            }
            Modification::MinBlockers(count)
            | Modification::MaxBlockers(count)
            | Modification::BlocksAdditional(count) => {
                if *count < 1 {
                    self.problem("a limit on blockers needs a count of at least one");
                }
            }
            Modification::SetCommanderColor => {
                if !self.scope.in_static {
                    self.problem(
                        "the color chosen for a commander is read by its static ability only",
                    );
                }
            }
            Modification::AddChosenSubtype
            | Modification::SetChosenColor
            | Modification::AddChosenColor
            | Modification::Lc4ChosenColorWords
            | Modification::R6001AddChosenAbilities
            | Modification::R121SetChosenName
            | Modification::SetLandTypesNthChosen(_) => {
                if !self.scope.in_static {
                    self.problem(
                        "the choice the source made as it entered is read by its static ability only",
                    );
                }
            }
            Modification::SwitchPT
            | Modification::AddType(_)
            | Modification::RemoveType(_)
            | Modification::SetTypes(_)
            | Modification::RemoveSupertype(_)
            | Modification::AddSupertype(_)
            | Modification::SetName(_)
            | Modification::R2013AllCreatureNames
            | Modification::ThisAbility
            | Modification::SetLoyalty(_)
            | Modification::AddSubtype(_)
            | Modification::R2051RemoveSubtype(_)
            | Modification::SetCreatureTypes(_)
            | Modification::Cle2SetArtifactTypes(_)
            | Modification::SetLandTypes(_)
            | Modification::SetLandTypesChosen(_)
            | Modification::SetCreatureTypesChosen(_)
            | Modification::AddCreatureTypeChosen(_)
            | Modification::AddLandTypeChosen(_)
            | Modification::ChangeTextChosen { .. }
            | Modification::ChangeTextChosenTo { .. }
            | Modification::R612ExchangeTextBoxes
            | Modification::SetColorsChosen(_)
            | Modification::AddAllCreatureTypes
            | Modification::SetColors(_)
            | Modification::AddColors(_)
            | Modification::AddProtectionFromChosenColor
            | Modification::AddProtectionFromChosenCardType
            | Modification::LoseThisAbility
            | Modification::LosePrinted(_)
            | Modification::LoseAbilities
            | Modification::LoseAbilitiesExceptMana
            | Modification::RemoveKeywordKind(_)
            | Modification::CantAttack
            | Modification::CantAttackYou(_)
            | Modification::CantAttackOwner(_)
            | Modification::CantBeBlockedUnlessAttackingOwner
            | Modification::CantBlock
            | Modification::R1012ControlKept
            | Modification::R3034CantBeEnchanted
            | Modification::DoesntUntap
            | Modification::R6700KeepsLastLoyalty
            | Modification::CantBeTurnedFaceUp
            | Modification::R119CantBeBeamedUp
            | Modification::CantBeBlocked
            | Modification::BlockedByAll
            | Modification::Goaded => {}
        }
    }

    /// An ability a modification grants is checked as the ability it is, in a scope of its own. An activated, a
    /// triggered, a static, a rule, a replacement or a cost-modifying ability can be granted (CR 613.1f): a keyword is
    /// `AddKeyword`, and the others work only as printed. A granted rule or replacement works from the battlefield, where
    /// the layers give it, or lets the card it is given to be cast from where it lies.
    fn granted(&mut self, granted: &Ability) {
        match granted {
            // A loyalty ability is an activated ability (CR 606.3): "Planeswalkers you control have '[0]: Proliferate.'"
            Ability::Activated { .. }
            | Ability::Loyalty { .. }
            | Ability::Triggered { .. }
            | Ability::Static { .. }
            | Ability::CostModifier { .. } => {}
            Ability::AltCast { .. } if self.r6701_spell_grant => {}
            // A card in a graveyard or in exile is given the permission to cast or play itself from there: `rule_zone` says
            // which rules work where.
            Ability::Rule {
                rule: GameRule::MayCast(permission),
                from: ZoneKind::Graveyard | ZoneKind::Exile,
                ..
            } if permission.what.0 == [Pred::This] => {}
            Ability::Rule { from, .. } | Ability::Replacement { from, .. } => {
                if !from.is_battlefield() {
                    self.problem("a granted rule or replacement works from the battlefield");
                }
            }
            _ => {
                self.problem("only an activated, a triggered, a static, a rule, a replacement or a cost-modifying ability can be granted (a keyword is `AddKeyword`)");
                return;
            }
        }
        // A given static ability is named by what gives it, so it cannot give abilities in turn, and a characteristic-defining
        // ability is printed on the card it defines (CR 604.3a).
        if let Ability::Static { mods, defining, .. } = granted {
            if *defining && !self.r121_copy_grant {
                self.problem("a static ability that is granted cannot be characteristic-defining");
            }
            if !self.r6701_effect_grant
                && mods
                    .iter()
                    .any(|modification| matches!(modification, Modification::GrantAbility(_)))
            {
                self.problem("a static ability that is granted cannot grant abilities in turn");
            }
        }
        let scope = std::mem::take(&mut self.scope);
        let outer = self.r6112_granted_outer.replace(scope.clone());
        let effect_grant = std::mem::replace(&mut self.r6701_effect_grant, false);
        self.nested += 1;
        self.at("GrantAbility", |w| w.ability(granted));
        self.nested -= 1;
        self.r6112_granted_outer = outer;
        self.r6701_effect_grant = effect_grant;
        self.scope = scope;
    }

    /// A characteristic-defining ability (CR 604.3a) defines the power and toughness, colours, types or subtypes of its own
    /// object with no condition, and works in every zone, so it names no zone.
    fn defining(
        &mut self,
        affected: &Ref,
        mods: &[Modification],
        conditional: bool,
        from: crate::refs::ZoneKind,
    ) {
        self.uses("Ability", "Static.Defining");
        if !matches!(affected, Ref::This) {
            self.at("affected", |w| {
                w.problem("a characteristic-defining ability affects only its own object (`This`)");
            });
        }
        if conditional {
            self.at("condition", |w| {
                w.problem("a characteristic-defining ability has no condition (CR 604.3a)");
            });
        }
        if !from.is_battlefield() {
            self.at("from", |w| {
                w.problem(
                    "a characteristic-defining ability works in every zone, so it names none",
                );
            });
        }
        for (i, modification) in mods.iter().enumerate() {
            let defines = matches!(
                modification,
                Modification::SetPT { .. }
                    | Modification::SetPower(_)
                    | Modification::SetToughness(_)
                    | Modification::SetColors(_)
                    | Modification::SetCommanderColor
                    | Modification::AddColors(_)
                    | Modification::AddType(_)
                    | Modification::AddSubtype(_)
                    | Modification::AddAllCreatureTypes
            );
            if !defines {
                self.at("mods", |w| {
                    w.at(format!("[{i}]"), |w| {
                        w.problem("a characteristic-defining ability only sets power and toughness, colours, types or subtypes");
                    });
                });
            }
        }
    }

    /// Refuses a word that is no subtype of any card (`Opponent`, `Spell`, `Basic`, `You`): a selector with it matches nothing.
    fn known_subtype(&mut self, subtype: &Subtype) {
        if !subtype.is_known() {
            self.problem(format!("`{}` is not a subtype", subtype.0));
        }
    }

    fn mods(&mut self, mods: &[Modification]) {
        if mods.is_empty() {
            self.problem("needs at least one modification");
        }
        for (i, modification) in mods.iter().enumerate() {
            self.at(format!("[{i}]"), |w| {
                w.modification(modification);
                if matches!(
                    modification,
                    Modification::ThisAbility | Modification::SetLoyalty(_)
                ) {
                    w.problem("a loyalty or this ability changes only the copiable values of a copy (`except`)");
                }
            });
        }
    }

    /// Notes the primitive a trigger pattern uses and refuses an expend of nothing.
    fn w11a_pattern_used(&mut self, pattern: &TriggerPattern) {
        self.uses("Trigger", &tag_of(pattern));
        if let TriggerPattern::Expend { n: 0, .. } = pattern {
            self.problem("expend needs a number of at least 1");
        }
    }

    /// The unlocker of a Room pattern, then what `w11a_pattern_used` records.
    fn dk1c5_pattern(&mut self, pattern: &TriggerPattern) {
        if let TriggerPattern::DoorUnlocked { who, .. } = pattern {
            self.at("who", |w| w.reference(who, Kind::Player));
        }
        self.w11a_pattern_used(pattern);
    }

    /// A creature that becomes blocked, and the blockers that count.
    fn becomes_blocked(&mut self, what: &Selector, by: &Selector) {
        self.at("what", |w| w.selector(what));
        self.at("by", |w| w.selector(by));
    }

    #[allow(clippy::too_many_lines)]
    fn trigger_pattern(&mut self, pattern: &TriggerPattern) {
        self.dk1c5_pattern(pattern);
        match pattern {
            TriggerPattern::ZoneChange { what, .. }
            | TriggerPattern::ResolvedToGraveyard { what }
            | TriggerPattern::FirstDrawRevealed { what }
            | TriggerPattern::Attacks { what }
            | TriggerPattern::AttacksAlone { what }
            | TriggerPattern::R6401Mentors { what } => {
                self.at("what", |w| w.selector(what));
            }
            TriggerPattern::AttacksPlayer { what, at }
            | TriggerPattern::AttacksPlayerOrPlaneswalker { what, at } => {
                self.at("what", |w| w.selector(what));
                self.at("at", |w| w.reference(at, Kind::Player));
            }
            TriggerPattern::ZoneChangeExcept {
                what,
                except,
                owner,
                ..
            } => {
                self.at("what", |w| w.selector(what));
                if let Some(owner) = owner {
                    self.at("owner", |w| w.reference(owner, Kind::Player));
                    if !matches!(
                        except,
                        ZoneKind::Hand
                            | ZoneKind::Library
                            | ZoneKind::Graveyard
                            | ZoneKind::Command
                    ) {
                        self.problem("an owner names a hand, library, graveyard or command zone");
                    }
                }
            }
            TriggerPattern::PlayerAttacks { by, at } => {
                self.at("by", |w| w.reference(by, Kind::Player));
                self.at("at", |w| w.reference(at, Kind::Player));
            }
            TriggerPattern::BecomesTarget { what, by } => {
                self.at("what", |w| w.selector(what));
                self.at("by", |w| w.selector(by));
            }
            TriggerPattern::PlayerBecomesTarget { who, by } => {
                self.at("who", |w| w.reference(who, Kind::Player));
                self.at("by", |w| w.selector(by));
            }
            TriggerPattern::R1043Loses { who, controlled } => {
                self.at("who", |w| w.reference(who, Kind::Player));
                self.at("controlled", |w| w.selector(controlled));
            }
            TriggerPattern::SpellCast { what, by }
            | TriggerPattern::SpellCopied { what, by }
            | TriggerPattern::Sacrificed { what, by }
            | TriggerPattern::Milled { what, by, .. } => {
                self.at("what", |w| w.selector(what));
                self.at("by", |w| w.reference(by, Kind::Player));
            }
            TriggerPattern::R110ThatCombatBegins(mark) => {
                if *mark != 0 {
                    self.problem("\"that combat\" is written as R110ThatCombatBegins 0");
                }
            }
            TriggerPattern::StepBegins { whose, .. } => {
                self.at("whose", |w| w.reference(whose, Kind::Player));
            }
            TriggerPattern::PutOnStack { what } => self.at("what", |w| w.selector(what)),
            TriggerPattern::DayNightChanges { .. }
            | TriggerPattern::DoorUnlocked { .. }
            | TriggerPattern::P170bCranked {}
            | TriggerPattern::Visit {}
            | TriggerPattern::Prize {}
            | TriggerPattern::R115ChoosesTargets { .. }
            | TriggerPattern::PhaseBegins {} => {}
            TriggerPattern::DealtExcess { what, .. } => self.at("what", |w| w.selector(what)),
            TriggerPattern::DealsToughnessDamage { source, .. }
            | TriggerPattern::R120DealsExactly { source, .. } => {
                self.at("source", |w| w.selector(source));
            }
            TriggerPattern::DealsDamage { source, to, .. } => {
                self.at("source", |w| w.selector(source));
                if let Some(to) = to {
                    self.at("to", |w| w.reference(to, Kind::Either));
                }
            }
            TriggerPattern::LifeGained { who }
            | TriggerPattern::DamagePrevented { who }
            | TriggerPattern::LifeLost { who }
            | TriggerPattern::BecomesMonarch { who }
            | TriggerPattern::TakesInitiative { who }
            | TriggerPattern::Ventured { who, .. }
            | TriggerPattern::RolledToVisit { who }
            | TriggerPattern::ClaimedPrize { who }
            | TriggerPattern::OpenedAttraction { who }
            | TriggerPattern::PlayerAttacked { who }
            | TriggerPattern::CompletedDungeon { who }
            | TriggerPattern::Proliferated { who }
            | TriggerPattern::RingTempts { who, .. }
            | TriggerPattern::CoinFlipWon { who }
            | TriggerPattern::W15cClashWon { who }
            | TriggerPattern::DiceRolled { who, .. }
            | TriggerPattern::Amassed { who }
            | TriggerPattern::Surveilled { who }
            | TriggerPattern::Bolstered { who }
            | TriggerPattern::Expend { who, .. }
            | TriggerPattern::W11cCrime { who }
            | TriggerPattern::R116Dilemma { who }
            | TriggerPattern::R120RandomAction { who }
            | TriggerPattern::R120AssistedCast { who }
            | TriggerPattern::PlayerCountersPut { who, .. } => {
                self.at("who", |w| w.reference(who, Kind::Player));
            }
            TriggerPattern::Drew { who, what, .. }
            | TriggerPattern::Did { who, what, .. }
            | TriggerPattern::VisitedAttraction { who, what } => {
                self.at("who", |w| w.reference(who, Kind::Player));
                self.at("what", |w| w.selector(what));
            }
            TriggerPattern::Discarded { what, by }
            | TriggerPattern::TappedForMana { what, by, .. }
            | TriggerPattern::Cycled { what, by } => {
                self.at("what", |w| w.selector(what));
                self.at("by", |w| w.reference(by, Kind::Player));
                if matches!(
                    pattern,
                    TriggerPattern::TappedForMana {
                        chosen_color: true,
                        ..
                    }
                ) {
                    self.uses("Trigger", "TappedForMana.ChosenColor");
                }
            }
            TriggerPattern::Tapped { what }
            | TriggerPattern::TappedNotAttacking { what }
            | TriggerPattern::Explored { what }
            | TriggerPattern::Connived { what }
            | TriggerPattern::BecomesMonstrous { what }
            | TriggerPattern::BecomesRenowned { what }
            | TriggerPattern::Exploits { what }
            | TriggerPattern::BecomesCrewed { what }
            | TriggerPattern::Ce6Crews { what, .. }
            | TriggerPattern::BecomesSaddled { what }
            | TriggerPattern::Exerted { what }
            | TriggerPattern::BecomesLevel { what, .. }
            | TriggerPattern::TurnedFaceUp { what }
            | TriggerPattern::Mutates { what }
            | TriggerPattern::Adapted { what }
            | TriggerPattern::Untapped { what, .. }
            | TriggerPattern::PhasedOut { what }
            | TriggerPattern::PhasedIn { what }
            | TriggerPattern::Unblocked { what }
            | TriggerPattern::CountersPut { what, .. }
            | TriggerPattern::CountersRemoved { what, .. }
            | TriggerPattern::FinalChapter { what, .. } => {
                self.at("what", |w| w.selector(what));
            }
            TriggerPattern::Blocks { what, blocking } => {
                self.at("what", |w| w.selector(what));
                self.at("blocking", |w| w.selector(blocking));
            }
            TriggerPattern::BecomesBlocked { what, by, .. } => self.becomes_blocked(what, by),
            TriggerPattern::Attached { what, to } => self.w11b_attached(what, to),
            TriggerPattern::Unattached { what, from } => self.w11b_attached(what, from),
            TriggerPattern::GroupAttacks { .. }
            | TriggerPattern::GroupAttacksAt { .. }
            | TriggerPattern::Clread17GroupAttacksWalker { .. }
            | TriggerPattern::Chapter { .. }
            | TriggerPattern::NthCounterPut { .. } => {
                self.w2e_counted(pattern);
            }
            TriggerPattern::State { .. } => {
                self.problem("a state is the whole pattern of a triggered ability");
            }
            TriggerPattern::AnyOf(patterns) => self.any_of(patterns),
            TriggerPattern::Batch(inner) => self.batch(inner),
            TriggerPattern::AllPlayers(_) => {
                self.problem("the players of a batch are named together only in a batch");
            }
            TriggerPattern::Nth { event, nth } => self.nth(event, *nth),
            TriggerPattern::R111AbilityTriggered { cause, .. } => {
                if matches!(**cause, TriggerPattern::R111AbilityTriggered { .. }) {
                    self.problem("an ability triggering is caused by another event");
                }
                self.at("cause", |w| w.trigger_pattern(cause));
            }
            TriggerPattern::R6701WhileActivating { inner, .. } => {
                if !matches!(**inner, TriggerPattern::ZoneChange { .. }) {
                    self.problem("an activation wraps one zone change");
                }
                self.at("inner", |w| w.trigger_pattern(inner));
            }
            TriggerPattern::R109WhileCasting { inner, .. } => {
                if !matches!(**inner, TriggerPattern::Sacrificed { .. }) {
                    self.problem("a cast wraps one sacrifice");
                }
                self.at("inner", |w| w.trigger_pattern(inner));
            }
            TriggerPattern::Caused { inner, by, source } => {
                self.at("source", |w| w.selector(source));
                if let Some(by) = by {
                    self.at("by", |w| w.reference(by, Kind::Player));
                }
                if matches!(
                    **inner,
                    TriggerPattern::Caused { .. } | TriggerPattern::State { .. }
                ) {
                    self.problem("a cause wraps one event or a batch of events");
                }
                self.at("inner", |w| w.trigger_pattern(inner));
            }
            TriggerPattern::R603Exactly { event, amount } => {
                let plain = |pattern: &TriggerPattern| {
                    matches!(
                        pattern,
                        TriggerPattern::DealsDamage { .. }
                            | TriggerPattern::LifeLost { .. }
                            | TriggerPattern::LifeGained { .. }
                    )
                };
                let fits = match &**event {
                    TriggerPattern::Caused { inner, .. } => plain(inner),
                    other => plain(other),
                };
                if !fits {
                    self.problem("an exact amount is of damage, life lost or life gained");
                }
                if *amount == 0 {
                    self.problem("an exact amount is at least 1");
                }
                self.at("event", |w| w.trigger_pattern(event));
            }
        }
    }

    /// "a player would put a permanent onto the battlefield": the permanent and the players.
    fn r614_put_onto(&mut self, what: &Selector, by: &Ref) {
        self.at("what", |w| w.selector(what));
        self.at("by", |w| w.reference(by, Kind::Player));
    }

    /// "is attached to": the attachment and what it is attached to.
    fn w11b_attached(&mut self, what: &Selector, to: &Selector) {
        self.at("what", |w| w.selector(what));
        self.at("to", |w| w.selector(to));
    }

    /// The patterns that count: the attackers of a `GroupAttacks` and the number of a `Chapter`.
    fn w2e_counted(&mut self, pattern: &TriggerPattern) {
        match pattern {
            TriggerPattern::Clread17GroupAttacksWalker { what, of } => {
                self.at("of", |w| w.reference(of, Kind::Player));
                self.at("what", |w| w.selector(what));
            }
            TriggerPattern::GroupAttacksAt {
                what,
                at,
                at_least,
                walkers,
                ..
            } => {
                if *walkers {
                    self.uses("Trigger", "GroupAttacksAt.Walkers");
                }
                self.at("at", |w| w.reference(at, Kind::Player));
                self.at("what", |w| w.selector(what));
                if *at_least == 0 {
                    self.at("at_least", |w| w.problem("at least one creature attacks"));
                }
            }
            TriggerPattern::GroupAttacks { what, at_least, .. } => {
                self.at("what", |w| w.selector(what));
                if *at_least == 0 {
                    self.at("at_least", |w| w.problem("at least one creature attacks"));
                }
            }
            TriggerPattern::Chapter { number } if *number == 0 => {
                self.at("number", |w| w.problem("the first chapter is 1"));
            }
            TriggerPattern::NthCounterPut { number, .. } if *number == 0 => {
                self.at("number", |w| w.problem("the first counter is 1"));
            }
            _ => {}
        }
    }

    /// The patterns of an `AnyOf`: at least two; a batch may be one of them ("When this enters and whenever one or more
    /// tokens you control deal combat damage to a player") but then the list holds events of one kind of pattern each.
    fn any_of(&mut self, patterns: &[TriggerPattern]) {
        if patterns.len() < 2 {
            self.problem("`AnyOf` needs at least two patterns");
        }
        for (i, inner) in patterns.iter().enumerate() {
            self.at(format!("[{i}]"), |w| w.trigger_pattern(inner));
        }
    }

    /// A batch is of one event that can happen to several things at once.
    fn batch(&mut self, inner: &TriggerPattern) {
        if let TriggerPattern::AllPlayers(event) = inner {
            if !matches!(
                **event,
                TriggerPattern::DealsDamage { .. }
                    | TriggerPattern::AttacksPlayer { .. }
                    | TriggerPattern::LifeLost { .. }
                    | TriggerPattern::R603Exactly { .. }
            ) {
                self.problem("one batch for all players is of damage, attacks or life lost");
            }
            self.at("AllPlayers", |w| w.batch(event));
            return;
        }
        if let TriggerPattern::AnyOf(members) = inner
            && (c6_gap_batch_of_moves(members) || en1_batch_of_targets(members))
        {
            self.at("Batch", |w| w.trigger_pattern(inner));
            return;
        }
        if matches!(
            inner,
            TriggerPattern::Batch(_)
                | TriggerPattern::Caused { .. }
                | TriggerPattern::R6701WhileActivating { .. }
                | TriggerPattern::R111AbilityTriggered { .. }
                | TriggerPattern::R109WhileCasting { .. }
                | TriggerPattern::Nth { .. }
                | TriggerPattern::AnyOf(_)
                | TriggerPattern::State { .. }
                | TriggerPattern::StepBegins { .. }
                | TriggerPattern::R110ThatCombatBegins(_)
                | TriggerPattern::BecomesMonarch { .. }
                | TriggerPattern::TakesInitiative { .. }
                | TriggerPattern::Ventured { .. }
                | TriggerPattern::P170bCranked {}
                | TriggerPattern::Visit {}
                | TriggerPattern::RolledToVisit { .. }
                | TriggerPattern::VisitedAttraction { .. }
                | TriggerPattern::Prize {}
                | TriggerPattern::PhaseBegins {}
                | TriggerPattern::ClaimedPrize { .. }
                | TriggerPattern::OpenedAttraction { .. }
                | TriggerPattern::CompletedDungeon { .. }
                | TriggerPattern::DoorUnlocked { .. }
                | TriggerPattern::DayNightChanges { .. }
                | TriggerPattern::Proliferated { .. }
                | TriggerPattern::RingTempts { .. }
                | TriggerPattern::CoinFlipWon { .. }
                | TriggerPattern::W15cClashWon { .. }
                | TriggerPattern::DiceRolled { .. }
                | TriggerPattern::Amassed { .. }
                | TriggerPattern::Explored { .. }
                | TriggerPattern::Connived { .. }
                | TriggerPattern::BecomesMonstrous { .. }
                | TriggerPattern::BecomesRenowned { .. }
                | TriggerPattern::Exploits { .. }
                | TriggerPattern::BecomesCrewed { .. }
                | TriggerPattern::Ce6Crews { .. }
                | TriggerPattern::BecomesSaddled { .. }
                | TriggerPattern::Exerted { .. }
                | TriggerPattern::BecomesLevel { .. }
                | TriggerPattern::TurnedFaceUp { .. }
                | TriggerPattern::Mutates { .. }
                | TriggerPattern::Adapted { .. }
                | TriggerPattern::Bolstered { .. }
                | TriggerPattern::Expend { .. }
                | TriggerPattern::W11cCrime { .. }
                | TriggerPattern::R116Dilemma { .. }
                | TriggerPattern::R120RandomAction { .. }
                | TriggerPattern::R120AssistedCast { .. }
                | TriggerPattern::Surveilled { .. }
                | TriggerPattern::SpellCast { .. }
                | TriggerPattern::GroupAttacks { .. }
                | TriggerPattern::GroupAttacksAt { .. }
                | TriggerPattern::Clread17GroupAttacksWalker { .. }
                | TriggerPattern::Chapter { .. }
                | TriggerPattern::NthCounterPut { .. }
        ) {
            self.problem("a batch is of one event that can happen to several things at once");
        }
        self.at("Batch", |w| w.trigger_pattern(inner));
    }
}

/// Whether a batch of several patterns is of one spell or ability that targets players and objects ("you and/or at least
/// one permanent you control becomes the target of a spell or ability").
fn en1_batch_of_targets(members: &[TriggerPattern]) -> bool {
    members.iter().all(|member| {
        matches!(
            member,
            TriggerPattern::BecomesTarget { .. } | TriggerPattern::PlayerBecomesTarget { .. }
        )
    })
}

/// Whether a batch of several patterns is of moves that each name the zone left, none of them the battlefield: the
/// engine judges those events together against the state after them, so one batch holds them all ("cards are put into
/// exile from your library and/or your graveyard").
fn c6_gap_batch_of_moves(members: &[TriggerPattern]) -> bool {
    members.iter().all(|member| {
        matches!(
            member,
            TriggerPattern::ZoneChange { from: Some(from), .. } if *from != ZoneKind::Battlefield
        )
    }) || leaves_for_zones(members)
        || r307c_exiled_together(members)
}

/// Moves of the same objects from the battlefield, each to a zone of its own ("one or more creatures leave the battlefield
/// without dying"): all of them look back, so they are one batch.
fn leaves_for_zones(members: &[TriggerPattern]) -> bool {
    let mut zones = Vec::new();
    let mut moved: Option<&Selector> = None;
    members.iter().all(|member| {
        let TriggerPattern::ZoneChange {
            what,
            from: Some(ZoneKind::Battlefield),
            to: Some(to),
        } = member
        else {
            return false;
        };
        let new = !zones.contains(to);
        zones.push(*to);
        new && *moved.get_or_insert(what) == what
    })
}

/// Moves into exile from different zones, the battlefield among them ("cards are put into exile from graveyards and/or
/// the battlefield"): the engine joins what leaves the battlefield and what leaves other zones into one trigger.
/// A move may be one a spell or ability of some player causes ("or a spell or ability you control exiles one or more
/// permanents from the battlefield", `Caused`).
fn r307c_exiled_together(members: &[TriggerPattern]) -> bool {
    let mut froms = Vec::new();
    for member in members {
        let member = match member {
            TriggerPattern::Caused { inner, .. } => &**inner,
            other => other,
        };
        let TriggerPattern::ZoneChange {
            from: Some(from),
            to: Some(ZoneKind::Exile),
            ..
        } = member
        else {
            return false;
        };
        if froms.contains(from) {
            return false;
        }
        froms.push(*from);
    }
    true
}

impl Walker<'_> {
    /// The nth time in a turn is counted for cards drawn, spells cast and life gained by a player, and for attacks,
    /// targets (of what anyone controls or the controller of the ability) and damage dealt to an object.
    fn nth(&mut self, event: &TriggerPattern, nth: u32) {
        if nth == 0 {
            self.at("nth", |w| w.problem("the first time is 1"));
        }
        let counted = match event {
            TriggerPattern::Drew { .. }
            | TriggerPattern::SpellCast { .. }
            | TriggerPattern::LifeGained { .. }
            | TriggerPattern::LifeLost { .. }
            | TriggerPattern::Surveilled { .. }
            // The times the permanent itself became tapped.
            | TriggerPattern::Tapped { .. }
            | TriggerPattern::Attacks { .. }
            | TriggerPattern::BecomesCrewed { .. }
            | TriggerPattern::BecomesSaddled { .. }
            // The counters put on an object, of any kind or of one kind.
            | TriggerPattern::CountersPut { .. }
            // The caster's spells, of which this one was helped.
            | TriggerPattern::R120AssistedCast { .. } => true,
            // Every die the player rolls, whatever its result.
            TriggerPattern::DiceRolled {
                highest: false,
                results,
                at_least: 0,
                each: true,
                ..
            } => results.is_empty(),
            // The investigations of the player.
            TriggerPattern::Did {
                action: crate::did::Action::Investigated,
                what,
                ..
            } => what.is_empty(),
            // Every cycling of the player, whatever the card.
            TriggerPattern::Cycled { what, .. } => what.0.iter().all(|p| *p == Pred::Other),
            // Tokens under the player's control, from no zone.
            TriggerPattern::ZoneChange {
                what,
                from: None,
                to,
            } => {
                what.0 == [Pred::Token, Pred::ControlledBy(Ref::You)]
                    && matches!(to, None | Some(ZoneKind::Battlefield))
            }
            TriggerPattern::BecomesTarget { by, .. } => {
                by.is_empty() || by.0 == [Pred::ControlledBy(Ref::You)]
            }
            // Damage is counted by batch for the object that is dealt it, from any source; only the first batch of a turn.
            TriggerPattern::Batch(inner) => {
                if nth != 1 {
                    self.at("nth", |w| w.problem("only the first batch of damage is counted"));
                }
                matches!(&**inner, TriggerPattern::DealsDamage {
                    source,
                    to: Some(to),
                    combat: None,
                } if source.is_empty() && !matches!(to, Ref::You | Ref::Opponents | Ref::EachPlayer | Ref::Defending))
                    // A player's first discards of the turn, of any card or of a kind.
                    || matches!(&**inner, TriggerPattern::Discarded { .. })
                    // The first cards of a kind put into the player's graveyard in the turn.
                    || inner.clfrst_kind().is_some()
            }
            // The times the card dealt combat damage to a player in a turn.
            TriggerPattern::DealsDamage {
                source,
                to: Some(Ref::EachPlayer),
                combat: Some(true),
            } => {
                self.uses("Nth", "R6018HitPlayer");
                source.0 == [Pred::This]
            }
            _ => false,
        };
        if !counted {
            self.problem(
                "only cards drawn, spells cast, life gained or lost, cards cycled, surveils, investigations, tokens you create, attacks, counters put on an object, becoming crewed or saddled, becoming a target of what anyone or you control, damage dealt to an object from any source, the card's combat damage to a player a player's first discards or the first cards of some types put into your graveyard are counted in a turn",
            );
        }
        self.at("event", |w| w.trigger_pattern(event));
    }

    /// The pattern of a triggered ability, the only place a state may stand. No event is behind a state, so nothing in
    /// it is the triggering one.
    fn trigger_when(&mut self, when: &TriggerPattern) {
        let TriggerPattern::State { condition } = when else {
            self.trigger_pattern(when);
            return;
        };
        self.uses("Trigger", "State");
        let saved = std::mem::replace(&mut self.scope.in_trigger, false);
        self.at("State", |w| w.at("condition", |w| w.condition(condition)));
        self.scope.in_trigger = saved;
    }

    fn target_spec(&mut self, spec: &TargetSpec) {
        // X is announced before the targets are chosen, so what may be targeted reads it.
        self.at("what", |w| w.targetable(&spec.what));
        self.at("bounds", |w| w.bounds(&spec.bounds));
        if let Some(divide) = &spec.divide {
            let all = match divide {
                Amount::DividedUpTo(most) => {
                    self.uses("Amount", "DividedUpTo");
                    most
                }
                all => all,
            };
            self.at("divide", |w| w.amount(all));
        }
    }

    fn targetable(&mut self, what: &Targetable) {
        match what {
            Targetable::Object(selector) => self.selector(selector),
            Targetable::Either(list) => {
                if list.len() < 2 {
                    self.problem("`Either` needs at least two kinds");
                }
                for (i, inner) in list.iter().enumerate() {
                    self.at(format!("[{i}]"), |w| w.targetable(inner));
                }
            }
            Targetable::PerPlayer { players, what } => {
                self.uses("Target", "PerPlayer");
                self.at("players", |w| w.reference(players, Kind::Player));
                self.at("what", |w| w.selector(what));
            }
            Targetable::Together { what, rule } => {
                self.uses("Target", "Together");
                if let TargetSet::TotalManaValueAtMost(most) = rule {
                    self.uses("Target", "TotalManaValue");
                    self.at("rule", |w| w.amount(most));
                }
                if *rule == TargetSet::SharedCreatureType {
                    self.uses("Target", "SharedCreatureType");
                }
                if let TargetSet::TotalPowerAtMost(most) = rule {
                    self.uses("Target", "TotalPower");
                    self.at("rule", |w| w.amount(most));
                }
                if matches!(
                    rule,
                    TargetSet::AllOrNone
                        | TargetSet::TotalPowerAtLeast(_)
                        | TargetSet::CardTypesAtLeast(_)
                ) {
                    self.problem("targets keep to no least total");
                }
                self.at("what", |w| w.targetable(what));
            }
            Targetable::Another { what, earlier } => {
                self.uses("Target", "Another");
                for index in earlier {
                    if usize::from(*index) >= self.scope.targets.len() {
                        self.problem(format!(
                            "`Another` names target {index}, which does not exist"
                        ));
                    }
                }
                self.at("what", |w| w.targetable(what));
            }
            Targetable::ChosenBy { who, what } => {
                self.uses("Target", "ChosenBy");
                self.at("who", |w| w.reference(who, Kind::Player));
                self.at("what", |w| w.targetable(what));
            }
            Targetable::R112OpponentChooses(what) => {
                self.uses("Target", "R112OpponentChooses");
                self.at("what", |w| w.targetable(what));
            }
            Targetable::AtRandom(what) => {
                self.uses("Target", "AtRandom");
                self.at("what", |w| w.targetable(what));
            }
            Targetable::PlayerAmong(among) => {
                self.uses("Target", "PlayerAmong");
                self.at("among", |w| w.reference(among, Kind::Player));
            }
            Targetable::Clread23AsChosen(among) => {
                self.uses("Target", "Clread23AsChosen");
                self.at("among", |w| w.reference(among, Kind::Player));
            }
            Targetable::AnyTarget | Targetable::Player | Targetable::Opponent => {}
        }
    }

    fn destination(&mut self, to: &Destination) {
        match to {
            Destination::Battlefield {
                under: Some(who), ..
            }
            | Destination::BattlefieldFaceDown { under: Some(who) } => {
                self.at("under", |w| w.reference(who, Kind::Player));
            }
            Destination::BattlefieldAttached { to, under, .. } => {
                self.at("to", |w| w.reference(to, Kind::Either));
                if let Some(who) = under {
                    self.at("under", |w| w.reference(who, Kind::Player));
                }
            }
            Destination::R122BattlefieldNoted { noted } => {
                self.uses("Move", "R122BattlefieldNoted");
                if self.scope.lookup(noted).is_none() {
                    self.problem(format!("`{noted}` names no note of counters made before"));
                }
            }
            Destination::BattlefieldEnchanting { only } => {
                self.at("only", |w| w.selector(only));
            }
            // The abilities it lists are its own on the battlefield, checked as granted ones are.
            Destination::R6008FaceDownAs {
                power,
                toughness,
                rules,
                ..
            } => {
                if *power < 0 || *toughness < 1 {
                    self.problem("a face-down creature lists a power of at least 0 and a toughness of at least 1");
                }
                for (i, rule) in rules.iter().enumerate() {
                    self.at(format!("rules[{i}]"), |w| w.granted(rule));
                }
            }
            // The changes are continuous effects of the resolving ability, so a static ability they give may give
            // abilities in turn, as one `Effect::Continuous` gives.
            Destination::R6502BattlefieldAs {
                becomes,
                r110_counters,
                r122_typed_counters,
                under,
                tapped,
                face_down,
            } => {
                if let Some(who) = under {
                    self.at("under", |w| w.reference(who, Kind::Player));
                }
                if *tapped {
                    self.uses("Effect", "Move.AsTapped");
                }
                if *face_down {
                    self.uses("Effect", "Move.AsFaceDown");
                }
                let effect_grant = std::mem::replace(&mut self.r6701_effect_grant, true);
                // Counters alone are a return "with X +1/+1 counters on it" that changes nothing else.
                if !becomes.is_empty()
                    || (r110_counters.is_empty() && r122_typed_counters.is_empty())
                {
                    self.at("becomes", |w| w.mods(becomes));
                }
                self.r6701_effect_grant = effect_grant;
                if !r110_counters.is_empty() {
                    self.uses("Effect", "Move.R110AsWithCounters");
                    self.at("r110_counters", |w| {
                        for (_, count) in r110_counters {
                            w.amount(count);
                        }
                    });
                }
                if !r122_typed_counters.is_empty() {
                    self.uses("Effect", "Move.R122TypedCounters");
                    self.at("r122_typed_counters", |w| {
                        for (filter, _, count) in r122_typed_counters {
                            w.selector(filter);
                            w.amount(count);
                        }
                    });
                }
            }
            _ => {}
        }
    }

    fn token(&mut self, token: &TokenRef) {
        match token {
            TokenRef::Named(id) => {
                if !self.tokens.contains(id) {
                    self.problem(format!(
                        "unknown token `{id}` (no file cards/tokens/{id}.json)"
                    ));
                }
                // What the token does is part of what the card needs: a card that makes a Treasure needs its mana ability.
                if self.nested < MOST_NESTED
                    && let Some(spec) = crate::builtin::token_spec(id)
                {
                    self.at(id.clone(), |w| w.token_spec(&spec, false));
                }
            }
            TokenRef::Custom(spec) => self.at("Custom", |w| w.token_spec(spec, false)),
            // The named card's own rules come with it when the game loads it to conjure.
            TokenRef::Card(name) => {
                if name.trim().is_empty() {
                    self.problem("a token copy of a card needs the card's name");
                }
                self.uses("Effect", "CreateToken.Card");
            }
            TokenRef::Sized {
                size,
                toughness,
                token,
            } => {
                self.at("size", |w| w.amount(size));
                if let Some(toughness) = toughness {
                    self.at("toughness", |w| w.amount(toughness));
                }
                self.at("token", |w| w.token_spec(token, true));
            }
            TokenRef::CopyOf { of, except, .. } => {
                self.at("of", |w| w.reference(of, Kind::Object));
                self.ep23_token_copy_exceptions(except);
            }
            TokenRef::EntersWith { token, count, .. } => {
                self.token(token);
                self.at("count", |w| w.amount(count));
                self.uses("Effect", "CreateToken.EntersWith");
            }
            TokenRef::P158WithTriggersOf { token, of } => {
                self.at("token", |w| w.token_spec(token, false));
                for named in of {
                    self.at("of", |w| w.reference(named, Kind::Object));
                }
                self.uses("Effect", "CreateToken.P158WithTriggersOf");
            }
            TokenRef::R4700OfChosen { size } => {
                self.at("size", |w| w.amount(size));
                self.uses("Effect", "CreateToken.R4700OfChosen");
            }
        }
    }

    /// The exceptions of a copy effect are changes to its copiable values; a modification that is not one waits.
    /// The exceptions of a copy that is not a permanent becoming a copy: keeping its own ability is not played there.
    /// A permanent that enters with counters and with a keyword, an ability or one more type (`ReplaceBy::WithCountersAnd`).
    fn enters_with_changes(
        &mut self,
        enters: bool,
        count: &Amount,
        given: &[Modification],
        more_kinds: bool,
    ) {
        if !enters {
            self.problem("`WithCountersAnd` replaces an `Enters`");
        }
        self.at("count", |w| w.amount(count));
        if given.iter().any(|given| {
            !matches!(
                given,
                Modification::AddKeyword(_)
                    | Modification::GrantAbility(_)
                    | Modification::AddType(_)
                    | Modification::AddSubtype(_)
            )
        }) {
            self.problem("a permanent enters with a keyword, an ability or one more type only");
        }
        // Counters of several kinds alone ("a +1/+1 counter, a flying counter, ... and a shield counter") need no change.
        if !(given.is_empty() && more_kinds) {
            self.at("mods", |w| w.mods(given));
        }
    }

    fn copy_exceptions_new_object(&mut self, except: &[Modification]) {
        if except.contains(&Modification::ThisAbility) {
            self.problem(THIS_ABILITY_BECOMES_ONLY);
        }
        // A starting loyalty or a power and toughness by an amount ("has starting loyalty X") is counted as the copy of
        // the spell is made (CR 707.9b).
        let (counted, rest): (Vec<Modification>, Vec<Modification>) =
            except.iter().cloned().partition(|modification| {
                matches!(modification, Modification::SetLoyalty(amount) if !matches!(amount, Amount::Fixed(_)))
                    || matches!(modification, Modification::SetPT { power, toughness }
                        if !matches!((power, toughness), (Amount::Fixed(_), Amount::Fixed(_))))
            });
        for (i, modification) in counted.iter().enumerate() {
            self.at(format!("except[{i}]"), |w| {
                w.modification(modification);
                w.uses("Copy", "Except.R116Counted");
            });
        }
        self.copy_exceptions(&rest);
    }

    /// The exceptions of a token that is a copy: base power and toughness set by amounts ("half that creature's power")
    /// are worked out as the token is made, a capability of their own.
    fn ep23_token_copy_exceptions(&mut self, except: &[Modification]) {
        if except.contains(&Modification::ThisAbility) {
            self.problem(THIS_ABILITY_BECOMES_ONLY);
        }
        for (i, modification) in except.iter().enumerate() {
            self.at(format!("except[{i}]"), |w| {
                w.modification(modification);
                if matches!(modification, Modification::SetPT { power, toughness }
                    if !matches!((power, toughness), (Amount::Fixed(_), Amount::Fixed(_))))
                {
                    w.uses("Copy", "Except.SetPT.Amount");
                } else if !crate::CardDefinition::new("").except(modification) {
                    w.uses("Copy", &format!("Except.{}", tag_of(modification)));
                }
            });
        }
    }

    /// The exceptions of a permanent entering as a copy: base power and toughness set by amounts ("equal to this
    /// creature's power and toughness") are worked out as it enters, a capability of their own.
    fn r6104_entering_copy_exceptions(&mut self, except: &[Modification]) {
        for (i, modification) in except.iter().enumerate() {
            self.at(format!("except[{i}]"), |w| {
                let held = std::mem::replace(&mut w.r121_copy_grant, true);
                let own_depth = std::mem::replace(&mut w.own_depth, w.nested + 1);
                w.modification(modification);
                w.own_depth = own_depth;
                w.r121_copy_grant = held;
                if matches!(modification, Modification::SetPT { power, toughness }
                    if !matches!((power, toughness), (Amount::Fixed(_), Amount::Fixed(_))))
                {
                    w.uses("Copy", "Except.SetPT.Amount");
                } else if !crate::CardDefinition::new("").except(modification) {
                    w.uses("Copy", &format!("Except.{}", tag_of(modification)));
                }
            });
        }
    }

    fn copy_exceptions(&mut self, except: &[Modification]) {
        for (i, modification) in except.iter().enumerate() {
            self.at(format!("except[{i}]"), |w| {
                w.modification(modification);
                if !crate::CardDefinition::new("").except(modification) {
                    w.uses("Copy", &format!("Except.{}", tag_of(modification)));
                }
            });
        }
    }

    fn token_spec(&mut self, spec: &TokenSpec, sized: bool) {
        self.rmt7_token_names.insert(spec.name.to_lowercase());
        if spec.name.is_empty() {
            self.problem("a token needs a name");
        }
        if spec.types.is_empty() {
            self.problem("a token needs at least one card type");
        }
        let creature = spec.types.contains(&mtg_core::card::CardType::Creature);
        // A Vehicle has a printed power and toughness too (CR 301.7): "create an X/X colorless Vehicle artifact token".
        let vehicle = spec.subtypes.iter().any(|subtype| subtype.0 == "Vehicle");
        if sized {
            if !(creature || vehicle) || spec.power.is_some() || spec.toughness.is_some() {
                self.problem("a token sized by an amount is a creature or a Vehicle with no power and toughness of its own");
            }
        } else if (creature || vehicle) != (spec.power.is_some() && spec.toughness.is_some()) {
            self.problem(
                "a creature token needs power and toughness (a Vehicle token too), any other token none",
            );
        }
        let saved = std::mem::take(&mut self.scope);
        let outside = std::mem::replace(&mut self.cle_in_token, true);
        self.nested += 1;
        let own_depth = std::mem::replace(&mut self.own_depth, self.nested);
        for (i, ability) in spec.abilities.iter().enumerate() {
            self.at(format!("abilities[{i}]"), |w| w.ability(ability));
        }
        self.own_depth = own_depth;
        self.nested -= 1;
        self.cle_in_token = outside;
        self.scope = saved;
    }

    /// An emblem: the players who get it, and its abilities, each of a kind a permanent can have, walked as the abilities
    /// of a token are (in a scope of their own).
    fn w6b_emblem(&mut self, who: &Ref, abilities: &[Ability]) {
        self.at("who", |w| w.reference(who, Kind::Player));
        if abilities.is_empty() {
            self.problem("an emblem needs at least one ability");
        }
        let values: BTreeSet<String> = self
            .scope
            .names
            .iter()
            .flat_map(|names| names.iter())
            .chain(self.scope.moved.iter())
            .filter(|(_, kind)| **kind == Kind::Value)
            .map(|(name, _)| name.clone())
            .collect();
        let outer_values = std::mem::replace(&mut self.r4702_emblem_values, values);
        let saved = std::mem::take(&mut self.scope);
        self.nested += 1;
        for (i, ability) in abilities.iter().enumerate() {
            if matches!(
                ability,
                Ability::Spell { .. } | Ability::Loyalty { .. } | Ability::Manual { .. }
            ) {
                self.problem("an emblem has no spell, loyalty or manual ability");
            }
            self.at(format!("abilities[{i}]"), |w| w.ability(ability));
        }
        self.nested -= 1;
        self.scope = saved;
        self.r4702_emblem_values = outer_values;
    }

    fn effect_list(&mut self, field: &str, list: &[Effect], top: bool) {
        self.effect_list_with(field, list, top, None);
    }

    /// What a reference names: a player, an object, or either when it is a name or a target of either kind.
    fn kind_of(&self, r: &Ref) -> Kind {
        match r {
            Ref::R110Seat(_)
            | Ref::R6112FixedPlayer(_)
            | Ref::R111LastDamagedYou(_)
            | Ref::R111BlockedController { .. }
            | Ref::R115Causer
            | Ref::R4700OtherChosen
            | Ref::You
            | Ref::Opponents
            | Ref::EachPlayer
            | Ref::AttachedPlayer
            | Ref::Monarch
            | Ref::Spotlit
            | Ref::Chosen
            | Ref::Promised
            | Ref::Attacked
            | Ref::Ce6Attacking
            | Ref::AttackedThisTurn
            | Ref::R6601HighestRollers
            | Ref::MostLife
            | Ref::Teammates
            | Ref::YourTeam
            | Ref::OtherPlayers
            | Ref::R6501PlayersFromYou
            | Ref::ActivePlayer
            | Ref::Chooser
            | Ref::Asker
            | Ref::ModesChooser
            | Ref::Defending
            | Ref::TriggeringPlayer
            | Ref::ControllerOf(_)
            | Ref::OpponentsOf(_)
            | Ref::OrController(_)
            | Ref::OwnerOf(_)
            | Ref::PlayersWhere { .. }
            | Ref::Seated { .. }
            | Ref::DealerPlayer
            | Ref::R6602FromYou => Kind::Player,
            Ref::Affected
            | Ref::LastExiledWith { .. }
            | Ref::R406PileTop { .. }
            | Ref::Delved
            | Ref::R114ChosenObject
            | Ref::R6702CraftedWith
            | Ref::Candidate
            | Ref::This
            | Ref::Dealer
            | Ref::Attached
            | Ref::Granter
            | Ref::Paid
            | Ref::Convoked
            | Ref::Ce6GotCounters { .. }
            | Ref::Arrived { .. }
            | Ref::Departed(_)
            | Ref::SourceOf(_)
            | Ref::R111Object(_)
            | Ref::CleMaker
            | Ref::R6072Source { .. }
            | Ref::Each(_) => Kind::Object,
            Ref::Target(index) => self
                .scope
                .targets
                .get(usize::from(*index))
                .map_or(Kind::Either, |t| t.0),
            Ref::Bound(name) => self.scope.lookup(name).unwrap_or(Kind::Either),
            Ref::Triggering
            | Ref::TriggeringFirst
            | Ref::Against
            | Ref::Remembered { .. }
            | Ref::Union(_) => Kind::Either,
        }
    }

    /// `RepeatEach`: the list it repeats over and the body, which sees the name of the one a pass is for.
    fn repeat_each(&mut self, over: &Ref, bind: &str, effects: &[Effect]) {
        self.at("over", |w| w.reference(over, Kind::Either));
        let kind = self.kind_of(over);
        if effects.is_empty() {
            self.problem("a repeat with nothing to do");
        }
        self.effect_list_with("effects", effects, false, Some((bind, kind)));
    }

    /// `RepeatWhile`: a condition read before each pass (after it, seeing what the pass bound, with `at_least_once`) and
    /// a body of at least one effect, with a bound on the passes.
    fn repeat_while(
        &mut self,
        condition: &Condition,
        effects: &[Effect],
        most: u32,
        at_least_once: bool,
        ask: Option<&Ref>,
    ) {
        if !at_least_once {
            self.at("condition", |w| w.condition(condition));
            if let Some(ask) = ask {
                self.at("ask", |w| w.reference(ask, Kind::Player));
            }
        }
        if effects.is_empty() {
            self.problem("a repeat with nothing to do");
        }
        if most == 0 || most > crate::effect::MOST_PASSES {
            self.problem(format!(
                "`most` is between 1 and {}",
                crate::effect::MOST_PASSES
            ));
        }
        if at_least_once {
            self.effect_list_open("effects", effects, false, None);
            self.at("condition", |w| w.condition(condition));
            if let Some(ask) = ask {
                self.at("ask", |w| w.reference(ask, Kind::Player));
            }
            self.scope.names.pop();
        } else {
            self.effect_list("effects", effects, false);
        }
    }

    /// `RollDice`: a die of at least two faces and rows that each hold a range of totals; several dice add up unless the
    /// roller chooses one result, which has no table and adds nothing.
    fn roll_dice(
        &mut self,
        who: &Ref,
        sides: u32,
        (dice, choose): (u32, bool),
        plus: &Amount,
        results: &[DieRow],
    ) {
        self.at("who", |w| w.reference(who, Kind::Player));
        if sides < 2 {
            self.problem("a die has at least two sides");
        }
        if choose && dice < 2 {
            self.problem("a choice of one result is among two or more dice");
        }
        if !choose && dice > 1 {
            // Several dice with no choice are read together ("for each different result").
            self.uses("Effect", "RollDice.Several");
            if !results.is_empty() || !plus.is_zero() {
                self.problem("several dice read together have no table and add nothing");
            }
        }
        if choose && (!results.is_empty() || !plus.is_zero()) {
            self.problem("a chosen result has no table and adds nothing");
        }
        self.at("plus", |w| w.amount(plus));
        for (i, row) in results.iter().enumerate() {
            self.at(format!("results[{i}]"), |w| {
                if row.to.is_some_and(|to| to < row.from) {
                    w.problem("a row ends below where it starts");
                }
                w.effect_list("effects", &row.effects, false);
            });
        }
    }

    /// `Vote`: at least two named choices that are names of their own, or the players or objects to vote for with the
    /// name of the winners or of every vote; a secret vote is on named choices, on players or on objects, never on both.
    fn vote(&mut self, options: &VoteFor, secret: bool, bind: Option<&str>, tally: Option<&str>) {
        let kind = match options {
            VoteFor::Named(names) => {
                if names.len() < 2 {
                    self.problem("a vote has at least two choices");
                }
                if bind.is_some() || tally.is_some() {
                    self.problem("a vote on named choices binds the choices, not a winner");
                }
                for name in names {
                    self.at("options", |w| w.bind(name, Kind::Player));
                }
                return;
            }
            VoteFor::Of(of) => {
                self.at("options", |w| w.reference(of, Kind::Either));
                self.kind_of(of)
            }
            VoteFor::AnotherPlayer => Kind::Player,
        };
        if secret && kind == Kind::Either {
            self.problem("a secret vote is on players or on objects, not both");
        }
        if bind.is_none() && tally.is_none() {
            self.problem("a vote on players or objects names its winners");
        }
        if let Some(name) = bind {
            self.at("as", |w| w.bind(name, kind));
        }
        if let Some(name) = tally {
            self.at("tally", |w| w.bind(name, kind));
        }
    }

    /// `FlipCoin`: the player and both lists; a flip with no list still counts for "whenever you win a coin flip".
    fn flip_coin(&mut self, who: &Ref, win: &[Effect], lose: &[Effect]) {
        self.at("who", |w| w.reference(who, Kind::Player));
        self.effect_list("win", win, false);
        self.effect_list("lose", lose, false);
    }

    /// `Clash`: the player and both lists, in which the opponent is bound.
    fn w9b_clash(&mut self, who: &Ref, win: &[Effect], lose: &[Effect]) {
        self.at("who", |w| w.reference(who, Kind::Player));
        let clashed = Some((crate::effect::W9B_CLASHED, Kind::Player));
        self.effect_list_with("win", win, false, clashed);
        self.effect_list_with("lose", lose, false, clashed);
    }

    /// An effect list in a scope of its own, with the name of a repeat pass bound when there is one.
    fn effect_list_with(
        &mut self,
        field: &str,
        list: &[Effect],
        top: bool,
        pass: Option<(&str, Kind)>,
    ) {
        self.effect_list_open(field, list, top, pass);
        self.scope.names.pop();
    }

    /// [`Self::effect_list_with`] with the scope of the names the list binds left open, for what reads them after it.
    fn effect_list_open(
        &mut self,
        field: &str,
        list: &[Effect],
        top: bool,
        pass: Option<(&str, Kind)>,
    ) {
        self.scope.names.push(BTreeMap::new());
        if let Some((name, kind)) = pass {
            self.at("as", |w| w.bind(name, kind));
        }
        let saved = (self.after, self.after_may);
        for (i, effect) in list.iter().enumerate() {
            let only = top && list.len() == 1;
            self.after = if i > 0 { After::Effect } else { After::Nothing };
            self.after_may = i > 0
                && matches!(
                    list.get(i - 1),
                    Some(
                        Effect::May { .. }
                            | Effect::Exile { .. }
                            // A move logs an event for each object moved, none for a card that was not there ("If you can't").
                            | Effect::Move { .. }
                            | Effect::CastFromZone { .. }
                            | Effect::Sacrifice { .. }
                            | Effect::SacrificeUpTo { .. }
                            | Effect::RemoveCounters { .. }
                            // Counters log an event only when at least one is put, none under "counters can't be put".
                            | Effect::PutCounters { .. }
                            // A discard logs an event for each card discarded, none from an empty hand.
                            | Effect::Discard { .. }
                            | Effect::R110MoveOneOrMore { .. }
                            // A guess binds "if you do" when a number was left to choose.
                            | Effect::R112GuessNumber { .. }
                            // An exchange happens whole or not at all, and a payment any number of times binds whether it paid.
                            | Effect::ExchangeControl { .. }
                            | Effect::PayAnyTimes { .. }
                            // A transformation (or conversion) logs its event only when the permanent turns over.
                            | Effect::Transform { .. }
                            // An assimilate binds whether it took anything; a fight logs `Fought` only when both creatures fight.
                            | Effect::R116Assimilate { .. }
                            | Effect::Fight { .. }
                    )
                );
            self.at(format!("{field}[{i}]"), |w| w.effect(effect, only));
        }
        (self.after, self.after_may) = saved;
    }

    /// The rider of mana that sets something off when it is spent to cast a spell: the player's own mana, a kind of spell
    /// that exists and effects that read the spell as `spell`.
    fn rider(&mut self, who: &Ref, rider: &WhenSpent) {
        if *who != Ref::You {
            self.problem("a rider is for the mana of the player who controls the ability");
        }
        let filter = &rider.spell;
        if filter.types.iter().any(|t| filter.without.contains(t)) {
            self.problem("a rider names a card type it also excludes");
        }
        if rider.source.is_some() {
            self.problem("the permanent of a rider is filled in by the engine");
        }
        if rider.effects.is_empty() {
            self.problem("a rider does nothing");
        }
        self.uses("Effect", "AddMana.WhenSpent");
        let saved = std::mem::replace(&mut self.scope.in_trigger, true);
        let outer = self.event.take();
        // "That ability" of "to cast a spell or activate an ability" is the doer.
        let dealer = std::mem::replace(&mut self.scope.dealer, rider.abilities);
        self.effect_list_with(
            "effects",
            &rider.effects,
            false,
            Some(("spell", Kind::Object)),
        );
        self.scope.dealer = dealer;
        self.event = outer;
        self.scope.in_trigger = saved;
    }

    /// The mana an effect adds: no list that adds nothing, a choice of at least two, and the amounts and conditions it reads.
    fn produce(&mut self, mana: &Produce) {
        match mana {
            Produce::Fixed(list) if list.is_empty() => self.problem("adds no mana"),
            Produce::ChosenColor(0)
            | Produce::CommanderIdentity(0)
            | Produce::ProducedBy { count: 0, .. } => self.problem("adds no mana"),
            Produce::AnyColor(count) | Produce::AnyCombination { count, .. }
                if count.fixed() == Some(0) =>
            {
                self.problem("adds no mana");
            }
            Produce::AnyColor(count) => {
                self.at("AnyColor", |w| w.amount(count));
            }
            Produce::AnyCombination { among, .. } if among.len() == 1 => {
                self.problem("a combination of one type is that mana");
            }
            Produce::AnyCombination { count, .. } => {
                self.at("AnyCombination", |w| w.at("count", |w| w.amount(count)));
            }
            Produce::OneOf(list) if list.len() < 2 => {
                self.problem("a choice of mana needs at least two types");
            }
            Produce::OneOfLists(lists) if lists.len() < 2 => {
                self.problem("a choice of mana needs at least two lists");
            }
            // "Two mana of different colors" is ten lists, which the engine keeps as ten sources (`MANA_COMBINATIONS`);
            // so is "two mana of any one color and two mana of any other color".
            Produce::OneOfLists(lists)
                if lists.len() > MANA_WAYS
                    && *mana != Produce::two_different_colors()
                    && *mana != Produce::two_pairs_of_colors() =>
            {
                self.problem("a choice of mana has at most six lists");
            }
            Produce::OneOfLists(lists) if lists.iter().any(Vec::is_empty) => {
                self.problem("a list of mana adds no mana");
            }
            Produce::ProducedBy { among, .. } => {
                self.at("ProducedBy", |w| w.at("among", |w| w.selector(among)));
            }
            Produce::AnyColorAmong(among) => {
                self.at("AnyColorAmong", |w| w.selector(among));
            }
            Produce::EachColorAmong(among) => {
                self.at("EachColorAmong", |w| w.selector(among));
            }
            Produce::CostOf(of) => {
                self.at("CostOf", |w| w.reference(of, Kind::Object));
            }
            Produce::ClpColoredCostOf(of) => {
                self.at("ClpColoredCostOf", |w| w.reference(of, Kind::Object));
            }
            Produce::Instead {
                base,
                when,
                instead,
            } => {
                self.at("Instead", |w| {
                    w.at("base", |w| w.produce(base));
                    w.at("when", |w| w.condition(when));
                    w.at("instead", |w| w.produce(instead));
                });
            }
            Produce::Fixed(_)
            | Produce::OneOf(_)
            | Produce::OneOfLists(_)
            | Produce::ChosenColor(_)
            | Produce::OrChosenColor(_)
            | Produce::CommanderIdentity(_)
            | Produce::Devotion
            | Produce::DraftedColors
            | Produce::Circled
            | Produce::R6501UnspentDoubled
            | Produce::R112Noted { .. }
            | Produce::R112OneOfCount { .. }
            | Produce::OfTapped => {}
        }
        // Mana the engine adds without a choice is a primitive of its own; a choice of mana is not.
        match mana {
            Produce::Fixed(_) => {}
            Produce::AnyColor(count) if count.fixed().is_some() => {}
            other => self.uses("Effect", &format!("AddMana.{}", tag_of(other))),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn effect(&mut self, effect: &Effect, only_effect: bool) {
        let tag = tag_of(effect);
        self.uses("Effect", &tag);
        // A discard at random needs the engine's randomness, which a discard of the player's choice does not.
        if matches!(effect, Effect::Discard { random: true, .. }) {
            self.uses("Effect", "Discard.Random");
        }
        // Another player than the effect's controller takes control of a player (Cruel Entertainment).
        if matches!(effect, Effect::ControlPlayer { by, .. } if *by != Ref::You) {
            self.uses("Effect", "ControlPlayer.By");
        }
        // One die for each of an amount, the highest kept, is a roll only an engine that knows it runs.
        if matches!(
            effect,
            Effect::RollDice {
                highest: Some(_),
                ..
            }
        ) {
            self.uses("Effect", "RollDice.Highest");
        }
        // A choice whose chosen objects differ in a quality needs the engine to keep them apart.
        if matches!(
            effect,
            Effect::Choose {
                differ: Some(_),
                ..
            }
        ) {
            self.uses("Effect", "Choose.Differ");
        }
        if matches!(
            effect,
            Effect::Discard {
                filter: Some(_),
                ..
            }
        ) {
            self.uses("Effect", "Discard.Filter");
        }
        if matches!(effect, Effect::Discard { by: Some(_), .. }) {
            self.uses("Effect", "Discard.Chooser");
        }
        // A move onto the battlefield needs entering permanents and a random order needs the engine's randomness;
        // a move to a hand, a graveyard or a library in the owner's order needs neither.
        if matches!(
            effect,
            Effect::Move {
                to: Destination::Battlefield {
                    transformed: true,
                    ..
                } | Destination::BattlefieldAttached {
                    transformed: true,
                    ..
                },
                ..
            }
        ) {
            self.uses("Effect", "Move.Transformed");
        }
        if matches!(
            effect,
            Effect::CastFromZone {
                transformed: true,
                ..
            }
        ) {
            self.uses("Effect", "CastFromZone.Transformed");
        }
        if matches!(
            effect,
            Effect::CastFromZone {
                at_most: Some(_),
                ..
            }
        ) {
            self.uses("Effect", "CastFromZone.AtMost");
        }
        if matches!(
            effect,
            Effect::CastFromZone { spell: Some(_), .. }
                | Effect::P160CastWithin { spell: Some(_), .. }
        ) {
            self.uses("Effect", "CastFromZone.Spell");
        }
        match effect {
            Effect::Move {
                to: Destination::Battlefield { .. },
                ..
            } => self.uses("Effect", "Move.Battlefield"),
            Effect::Move {
                to: Destination::Command,
                ..
            } => self.uses("Effect", "Move.Command"),
            Effect::Move {
                to: Destination::BattlefieldAttached { .. },
                ..
            } => {
                self.uses("Effect", "Move.Battlefield");
                self.uses("Effect", "Move.Attached");
            }
            Effect::Move {
                to: Destination::BattlefieldEnchanting { .. },
                ..
            } => {
                self.uses("Effect", "Move.Battlefield");
                self.uses("Effect", "Move.Enchanting");
            }
            Effect::Move {
                to: Destination::R6502BattlefieldAs { .. },
                ..
            } => {
                self.uses("Effect", "Move.Battlefield");
                self.uses("Effect", "Move.R6502As");
            }
            Effect::Move {
                to: Destination::BattlefieldFaceDown { .. },
                ..
            } => {
                self.uses("Effect", "Move.Battlefield");
                self.uses("Effect", "Move.FaceDown");
            }
            Effect::Move {
                to: Destination::R6008FaceDownAs { .. },
                ..
            } => {
                self.uses("Effect", "Move.Battlefield");
                self.uses("Effect", "Move.R6008FaceDownAs");
            }
            Effect::Move {
                to:
                    Destination::Library {
                        place: Place::Top,
                        order: Some(Order::Random),
                    },
                ..
            } => self.uses("Effect", "Move.Random.Top"),
            Effect::Move {
                to:
                    Destination::Library {
                        place: Place::Below(_),
                        order: Some(Order::Random),
                    },
                ..
            } => self.uses("Effect", "Move.Random.Below"),
            _ => {}
        }
        self.at(tag, |w| match effect {
            Effect::Draw { who, count, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::Scry { who, count } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
            }
            Effect::Surveil {
                who,
                count,
                bind,
                kept,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
                if let Some(name) = kept {
                    w.at("kept_as", |w| w.bind_kept(name, Kind::Object));
                }
            }
            Effect::Conjure {
                who,
                name,
                zone,
                count,
            } => {
                if name.is_empty() {
                    w.problem("a conjured card has a name");
                }
                if !matches!(
                    zone,
                    ZoneKind::Hand | ZoneKind::Library | ZoneKind::Graveyard | ZoneKind::Exile
                ) {
                    w.problem("a card is conjured into a hand, a library, a graveyard or exile");
                }
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
            }
            Effect::CleRoomHalf { who, from, bind } => {
                if from.is_empty() || from.iter().any(|name| name.trim().is_empty()) {
                    w.problem("a Room picked at random is picked among named cards");
                }
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::Meld { with, into, .. } => {
                if into.is_empty() {
                    w.problem("a meld names the card it melds into");
                }
                if !with.0.iter().any(|pred| matches!(pred, Pred::Named(_))) {
                    w.problem("a meld names its partner");
                }
                w.at("with", |w| w.selector(with));
            }
            Effect::Seek { who, filter, count } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("filter", |w| w.selector(filter));
                w.at("count", |w| w.amount(count));
            }
            Effect::Mill { who, count, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::Discard {
                who,
                count,
                filter,
                by,
                bind,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(by) = by {
                    w.at("by", |w| w.reference(by, Kind::Player));
                }
                w.at("count", |w| w.amount(count));
                if let Some(filter) = filter {
                    w.at("filter", |w| w.selector(filter));
                }
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_kept(name, Kind::Object));
                    // The number discarded, as for a step that moved its objects (`bind_moved`).
                    w.scope.numbers.insert(format!("{name}~moved"));
                }
            }
            Effect::PlayerLooksAtTop {
                who,
                of,
                count,
                bind,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("of", |w| w.reference(of, Kind::Player));
                w.at("count", |w| w.amount(count));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::ClePutBack { who, what } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::LookAtTop { who, count, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::ExileTop {
                who,
                count,
                bind,
                sealed,
                r406_held_by,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                w.at("as", |w| w.bind(bind, Kind::Object));
                if let Some(looker) = r406_held_by {
                    if *sealed {
                        w.problem("cards one player exiles to look at are not sealed");
                    }
                    w.uses("Effect", "ExileTop.R406HeldBy");
                    w.at("r406_held_by", |w| w.reference(looker, Kind::Player));
                }
            }
            Effect::R707ExileSpell {
                what,
                bind,
                player_as,
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
                w.at("player_as", |w| w.bind(player_as, Kind::Player));
            }
            Effect::R707PutBack { who, what } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::R406TurnUpExiled { what, bind } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::R123ExileContest { who, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("as", |w| w.bind(bind, Kind::Player));
            }
            Effect::R115RevealContest { who, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("as", |w| w.bind(bind, Kind::Player));
            }
            Effect::R122NoteCounters { what, bind } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::BecomeForetold { what } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::FaceDownPile {
                what, top, then, ..
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("top", |w| w.amount(top));
                if *then == crate::effect::PileFate::R406Kept {
                    w.uses("Effect", "FaceDownPile.R406Kept");
                }
            }
            Effect::Manifest {
                who,
                count,
                from,
                cards,
                bind,
            }
            | Effect::Cloak {
                who,
                count,
                from,
                cards,
                bind,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(cards) = cards {
                    w.at("cards", |w| w.reference(cards, Kind::Object));
                }
                w.at("count", |w| w.amount(count));
                if let Some(library) = from {
                    w.at("library", |w| w.reference(library, Kind::Player));
                }
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::R113PhaseIn { what } => {
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::R114CopySpellOnto { what, onto } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("onto", |w| w.reference(onto, Kind::Either));
            }
            Effect::PhaseOut {
                what, duration, held, ..
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(held) = held {
                    w.uses("PhaseOut", "Held");
                    w.uses("Rule", "Cant.PhaseIn");
                    // The rule ends as a rule of `Effect::Rule` does (`RuleEffect::is_active`).
                    if matches!(held, Duration::WhileYouControlSource | Duration::WhileSourceTapped) {
                        w.uses("Rule", &format!("Duration.{}", tag_of(held)));
                    }
                }
                // The engine phases them in when the source leaves the battlefield, and knows no other duration.
                if let Some(duration) = duration.as_ref().filter(|d| **d != Duration::WhileSourceOnBattlefield) {
                    w.uses("PhaseOut", &format!("Duration.{}", tag_of(duration)));
                }
            }
            Effect::Exile {
                what,
                bind,
                duration,
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
                // The engine returns the cards when the source leaves the battlefield or an opponent becomes the monarch,
                // and no other duration.
                let known = |d: &Duration| {
                    matches!(
                        d,
                        Duration::WhileSourceOnBattlefield | Duration::UntilOpponentBecomesMonarch
                    )
                };
                if let Some(duration) = duration.as_ref().filter(|d| !known(d)) {
                    w.uses("Exile", &format!("Duration.{}", tag_of(duration)));
                }
            }
            Effect::ExileHidden {
                what,
                bind,
                held,
                sealed,
            } => {
                if *held && *sealed {
                    w.problem("a card exiled face down is held by a player or sealed, not both");
                }
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::R112DoubleX { what } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::R123XBecomes { what, .. } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::Counter { what, bind } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::Tap { what, bind } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::LookAtHand { of, only } => {
                w.at("of", |w| w.reference(of, Kind::Player));
                if let Some(only) = only {
                    w.uses("Effect", "LookAtHand.Only");
                    w.at("only", |w| w.reference(only, Kind::Object));
                }
            }
            Effect::LookAtFaceDown { what } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::Reveal { what }
            | Effect::Untap { what }
            | Effect::TapOrUntap { what }
            | Effect::Transform { what }
            | Effect::Flip { what }
            | Effect::TurnFaceUp { what }
            | Effect::TurnFaceDown { what }
            | Effect::R6701TurnFaceDownHorror { what }
            | Effect::LockOrUnlockDoor { what }
            | Effect::CleUnlockDoorOf { what }
            | Effect::Prepare { what }
            | Effect::Unprepare { what }
            | Effect::Suspect { what }
            | Effect::Unsuspect { what }
            | Effect::Solve { what }
            | Effect::Harness { what }
            | Effect::Plot { what }
            | Effect::Goad { what }
            | Effect::EndGoad { what }
            | Effect::Explore { what }
            | Effect::GainSuspend { what, .. }
            => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::Connive { what, count } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("count", |w| w.amount(count));
            }
            Effect::Destroy { what, bind, .. } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::RestartGame { keep } => w.at("keep", |w| w.selector(keep)),
            Effect::Fight {
                what,
                with,
                excess_as,
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("with", |w| w.reference(with, Kind::Object));
                if let Some(name) = excess_as {
                    w.uses("Effect", "Fight.Excess");
                    w.at("excess_as", |w| w.bind(name, Kind::Either));
                    w.scope.numbers.insert(name.clone());
                }
            }
            Effect::Remember {
                what, per, ce7_on, ..
            } => {
                w.at("what", |w| w.reference(what, Kind::Either));
                if let Some(on) = ce7_on {
                    w.at("ce7_on", |w| w.reference(on, Kind::Object));
                    if per.is_some() {
                        w.problem("a memory is kept for each player or on other objects, not both");
                    }
                }
                if let Some(per) = per {
                    w.at("per", |w| w.reference(per, Kind::Player));
                }
            }
            Effect::R112GuessNumber {
                min,
                max,
                guesser,
                bind,
                guess_as,
                guesser_as,
            } => {
                if min > max {
                    w.problem(format!("the minimum {min} is above the maximum {max}"));
                }
                w.at("guesser", |w| w.reference(guesser, Kind::Player));
                w.at("as", |w| w.bind_kept(bind, Kind::Value));
                w.at("guess_as", |w| w.bind_kept(guess_as, Kind::Value));
                w.at("guesser_as", |w| w.bind_kept(guesser_as, Kind::Player));
            }
            Effect::R112RollStore { sides, dice, .. } => {
                if *sides < 2 || *dice == 0 {
                    w.problem("a stored roll rolls one or more dice of two or more sides");
                }
            }
            Effect::R112RerollStored { sides, .. } => {
                if *sides < 2 {
                    w.problem("a reroll rolls dice of two or more sides");
                }
            }
            Effect::R112Piles {
                who,
                what,
                piles,
                face_down,
                pick,
                chosen_as,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
                if piles.len() < 2 {
                    w.problem("objects are separated into two or more piles");
                }
                if face_down.iter().any(|pile| !piles.contains(pile)) {
                    w.problem("a face-down pile is one of the piles");
                }
                if pick.is_some() != chosen_as.is_some() {
                    w.problem("a pile is chosen exactly when the chosen piles have a name");
                }
                if let Some(crate::effect::R112PilePick::By(chooser)) = pick {
                    w.at("pick", |w| w.reference(chooser, Kind::Player));
                }
                for pile in piles {
                    w.at("piles", |w| w.bind_kept(pile, Kind::Object));
                }
                if let Some(name) = chosen_as {
                    w.at("as", |w| w.bind_kept(name, Kind::Object));
                }
            }
            Effect::R114StoreValue { value, .. } => w.at("value", |w| w.amount(value)),
            Effect::RememberValue { value, per, .. } => {
                w.at("value", |w| w.amount(value));
                if let Some(per) = per {
                    w.at("per", |w| w.reference(per, Kind::Player));
                }
            }
            Effect::Encode { what, on } | Effect::Haunt { what, on } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("on", |w| w.reference(on, Kind::Object));
            }
            Effect::CopyCard { who, what, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::CopyNamedCard { who, chosen, bind } => {
                w.chosen_as(chosen);
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::R6008CopyNoted { who, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::Parade { what } => w.at("what", |w| w.selector(what)),
            Effect::PutSticker { who, on, up_to, .. } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("on", |w| w.selector(on));
                if *up_to == 1 {
                    w.problem("one sticker is `up_to` 0");
                }
            }
            Effect::Incubate { who, count }
            | Effect::OpenAttraction { who, count }
            | Effect::P170bAssemble { who, count } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
            }
            Effect::Amass {
                who, count, bind, ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::Monstrosity { count }
            | Effect::Renown { count }
            | Effect::Adapt { count }
            | Effect::Fabricate { count }
            | Effect::Empower { count } => w.at("count", |w| w.amount(count)),
            Effect::Bolster { count, bind } => {
                w.at("count", |w| w.amount(count));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::Search {
                who,
                of,
                zone,
                also,
                filter,
                count,
                differ,
                bind,
                ..
            } => {
                if let Some(rule) = differ {
                    let apart = matches!(rule, TargetSet::DifferentManaValues | TargetSet::DifferentPowers);
                    if *rule == TargetSet::AllOrNone {
                        w.uses("Search", "AllOrNone");
                        if count.max.is_none() {
                            w.problem("a search for exactly so many cards says how many");
                        }
                    } else {
                        w.uses("Search", "Differ");
                    }
                    if !(apart || *rule == TargetSet::AllOrNone) || !also.is_empty() {
                        w.problem("a search keeps apart the powers or mana values of the cards of one zone");
                    }
                }
                if let Some(of) = of {
                    w.uses("Search", "Of");
                    if !also.is_empty() {
                        w.uses("Search", "OfZones");
                    }
                    w.at("of", |w| w.reference(of, Kind::Player));
                }
                if !also.is_empty() {
                    w.uses("Search", "Zones");
                    let zones: Vec<_> = std::iter::once(zone).chain(also).collect();
                    let searchable = |z: &&ZoneKind| matches!(z, ZoneKind::Library | ZoneKind::Hand | ZoneKind::Graveyard | ZoneKind::Exile);
                    // Outside the game finds nothing in Commander (no sideboard), so it is only ever one more zone named.
                    let named = |(at, z): (usize, &&ZoneKind)| searchable(z) || (at > 0 && **z == ZoneKind::Outside && of.is_none());
                    if !zones.iter().enumerate().all(named) || zones.iter().enumerate().any(|(at, z)| zones[..at].contains(z)) {
                        w.problem("a search of several zones names a library, hand, graveyard or exile, each once, and outside the game only after them");
                    }
                }
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("filter", |w| w.selector(filter));
                w.at("count", |w| w.bounds(count));
                w.at("as", |w| w.bind_kept(bind, Kind::Object));
            }
            Effect::ExileUntil {
                who,
                filter,
                total,
                r120_count,
                bind,
                exiled_as,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("filter", |w| w.selector(filter));
                if let Some(count) = r120_count {
                    w.uses("ExileUntil", "Count");
                    w.at("r120_count", |w| w.amount(count));
                }
                if let Some(total) = total {
                    w.uses("ExileUntil", "Total");
                    w.at("total", |w| w.amount(total));
                }
                w.at("as", |w| w.bind(bind, Kind::Object));
                w.at("exiled_as", |w| w.bind(exiled_as, Kind::Object));
            }
            Effect::RevealUntil {
                who,
                filter,
                count,
                most,
                bind,
                revealed_as,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("filter", |w| w.selector(filter));
                w.at("count", |w| w.amount(count));
                if let Some(most) = most {
                    w.uses("RevealUntil", "Most");
                    w.at("most", |w| w.amount(most));
                }
                w.at("as", |w| w.bind(bind, Kind::Object));
                w.at("revealed_as", |w| w.bind(revealed_as, Kind::Object));
            }
            Effect::CastFromZone {
                who,
                what,
                way,
                bind,
                otherwise,
                rather,
                additional,
                free,
                at_most,
                spell,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
                if let Some(most) = at_most {
                    w.at("at_most", |w| w.amount(most));
                }
                if let Some(spell) = spell {
                    w.at("spell", |w| w.selector(spell));
                }
                if let Some(cost) = rather {
                    if *free || way.is_some() {
                        w.problem("a card cast for another cost is not cast free or for a way of its own");
                    }
                    w.at("rather", |w| w.rather_cost(cost));
                }
                if let Some(cost) = additional {
                    w.at("additional", |w| w.permission_cost(cost));
                }
                if let Some(way) = way
                    && !matches!(
                        way,
                        CastWay::Madness
                            | CastWay::Miracle
                            | CastWay::Suspend
                            | CastWay::R122SuspendCost
                            | CastWay::R6008FaceDown
                    )
                {
                    w.problem("only madness, miracle, suspend and a face-down cast by an effect are cast for a way of their own");
                }
                if *way == Some(CastWay::R122SuspendCost) {
                    w.uses("CastWay", "R122SuspendCost");
                }
                if *way == Some(CastWay::R6008FaceDown) {
                    if !*free {
                        w.problem("a card cast face down by an effect is cast free");
                    }
                    w.uses("CastWay", "R6008FaceDown");
                }
                w.effect_list("otherwise", otherwise, false);
                if let Some(name) = bind {
                    w.bind(name, Kind::Object);
                }
            }
            Effect::P160CastWithin {
                who,
                from,
                most,
                spell,
                total,
                bind,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("from", |w| w.reference(from, Kind::Object));
                if let Some(most) = most {
                    w.at("most", |w| w.amount(most));
                }
                if let Some(spell) = spell {
                    w.at("spell", |w| w.selector(spell));
                }
                if let Some(total) = total {
                    w.at("total", |w| w.amount(total));
                }
                if let Some(name) = bind {
                    w.bind(name, Kind::Object);
                }
            }
            Effect::Bind { what, bind, adds } => {
                w.at("what", |w| w.reference(what, Kind::Either));
                let kind = w.kind_of(what);
                // What an adding bind gathered over the passes of a repeat is read after it.
                if *adds {
                    w.at("as", |w| w.bind_kept(bind, kind));
                } else {
                    w.at("as", |w| w.bind(bind, kind));
                }
            }
            Effect::Let { bind, amount } => {
                w.at("amount", |w| w.amount(amount));
                w.at("as", |w| w.bind(bind, Kind::Either));
                w.scope.numbers.insert(bind.clone());
            }
            Effect::Choose {
                who,
                from,
                count,
                bind,
                rest_as,
                differ,
            } => {
                // A choice among players ("an opponent", CR 800.4) binds players; any other binds objects.
                let kind = match w.kind_of(from) {
                    Kind::Player => Kind::Player,
                    _ => Kind::Object,
                };
                match differ {
                    Some(_) if kind == Kind::Player => {
                        w.at("differ", |w| w.problem("players chosen differ by nothing"));
                    }
                    None
                    | Some(
                        TargetSet::DifferentNames
                        | TargetSet::DifferentPowers
                        | TargetSet::DifferentManaValues
                        | TargetSet::DifferentControllers,
                    ) => {}
                    Some(TargetSet::DifferentColorSets) => w.uses("Choose", "DifferentColorSets"),
                    Some(TargetSet::TotalPowerAtLeast(least) | TargetSet::CardTypesAtLeast(least)) => {
                        w.uses("Choose", "AtLeast");
                        w.at("differ", |w| w.amount(least));
                    }
                    Some(TargetSet::OneOfEachType(types)) => {
                        w.uses("Choose", "OneOfEachType");
                        let twice = (types.iter().enumerate()).any(|(at, one)| types[..at].contains(one));
                        if types.len() < 2 || twice {
                            w.at("differ", |w| w.problem("a choice of one of each type names several types once"));
                        }
                    }
                    Some(_) => w.at("differ", |w| {
                        w.problem("a choice keeps apart names, powers, mana values or controllers");
                    }),
                }
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("from", |w| w.reference(from, kind));
                w.at("count", |w| w.bounds(count));
                w.at("as", |w| w.bind_kept(bind, kind));
                if let Some(rest) = rest_as {
                    w.at("rest_as", |w| w.bind(rest, kind));
                }
            }
            Effect::ChooseWithin {
                who,
                from,
                within,
                bind,
                rest_as,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("from", |w| w.reference(from, Kind::Object));
                match within {
                    TargetSet::TotalPowerAtMost(most) | TargetSet::TotalManaValueAtMost(most) => {
                        w.at("within", |w| w.amount(most));
                    }
                    _ => w.at("within", |w| w.problem("only a total of powers or mana values")),
                }
                w.at("as", |w| w.bind_kept(bind, Kind::Object));
                if let Some(rest) = rest_as {
                    w.at("rest_as", |w| w.bind(rest, Kind::Object));
                }
            }
            Effect::ChooseValue { who, kind, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.value_kind(kind);
                w.at("as", |w| w.bind(bind, Kind::Value));
            }
            Effect::ChooseAtRandom { from, count, bind } => {
                // A pick among players ("an opponent at random") binds players; any other binds objects.
                let kind = match w.kind_of(from) {
                    Kind::Player => Kind::Player,
                    _ => Kind::Object,
                };
                w.at("from", |w| w.reference(from, kind));
                w.at("count", |w| w.amount(count));
                w.at("as", |w| w.bind(bind, kind));
            }
            Effect::Attach { what, to, bind } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("to", |w| w.reference(to, Kind::Either));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::Unattach { what }
            | Effect::R5084JoinTheirAttack { what }
            | Effect::JoinAttack {
                what,
                against: None,
            }
            | Effect::Reattack {
                what, r109_to: None, ..
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::Reattack {
                what,
                r109_to: Some(to),
                ..
            } => {
                w.uses("Effect", "Reattack.R109To");
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("r109_to", |w| w.reference(to, Kind::Player));
            }
            Effect::JoinAttack {
                what,
                against: Some(against),
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("against", |w| w.reference(against, Kind::Either));
            }
            Effect::Proliferate { who, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::MyriadCopies { of, bind } => {
                w.at("of", |w| w.reference(of, Kind::Object));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
            }
            Effect::Shuffle { who }
            | Effect::WinGame { who }
            | Effect::LoseGame { who }

            | Effect::BecomeMonarch { who }
            | Effect::ReduceSpeed { who }
            | Effect::IncreaseSpeed { who }
            | Effect::RingTempts { who }
            | Effect::TakeInitiative { who }
            | Effect::Venture { who, .. }
            | Effect::RollToVisit { who }
            | Effect::ClaimPrize { who }
            | Effect::UnlockDoor { who }
            | Effect::TimeTravel { who }
            | Effect::Learn { who }
            | Effect::R111OrderGraveyard { who }
            | Effect::Exploit { who } => {
                w.at("who", |w| w.reference(who, Kind::Player));
            }
            Effect::R6701ControlCombat { who } => w.at("who", |w| w.reference(who, Kind::Player)),
            Effect::ControlPlayer {
                who,
                by,
                extra_turn,
                while_resolving,
                land_mana,
            } => {
                if *land_mana {
                    w.uses("Effect", "ControlPlayer.LandMana");
                    if while_resolving.is_none() {
                        w.problem("mana of lands alone goes with a control while a spell resolves");
                    }
                }
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("by", |w| w.reference(by, Kind::Player));
                if let Some(spell) = while_resolving {
                    w.uses("Effect", "ControlPlayer.WhileResolving");
                    w.at("while_resolving", |w| w.reference(spell, Kind::Object));
                    if *extra_turn {
                        w.problem("an extra turn follows a control of a turn only");
                    }
                }
            }
            Effect::Performed {
                action,
                who,
                times,
                card,
                value,
                to,
            } => w.l31a_performed(*action, who, times, (card.as_ref(), value.as_ref(), to.as_ref())),
            Effect::Enlist { what } => {
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::Pair { what, with } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("with", |w| w.reference(with, Kind::Object));
            }
            Effect::ExtraTurn {
                who, count, at_end, ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                w.effect_list("at_end", at_end, false);
            }
            Effect::CreateEmblem { who, abilities }
            | Effect::R6051PlayerGains { who, abilities } => w.w6b_emblem(who, abilities),
            Effect::AddPhase { phases, .. } => {
                if phases.is_empty() {
                    w.problem("an added phase list names no phase");
                }
            }
            Effect::Move { what, to, bind } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("to", |w| w.destination(to));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::Sacrifice { who, filter, count, bind }
            | Effect::SacrificeUpTo { who, filter, count, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("filter", |w| w.selector(filter));
                w.at("count", |w| w.amount(count));
                if let Some(name) = bind {
                    w.at("as", |w| w.bind_moved(name));
                }
            }
            Effect::Balance { what } => {
                if let crate::effect::Balanced::Permanents(filter) = what {
                    w.at("what", |w| w.selector(filter));
                }
            }
            Effect::DealDamage { source, to, amount, excess, unpreventable } => {
                if *unpreventable {
                    w.uses("Effect", "DealDamage.Unpreventable");
                }
                if let Some(source) = source {
                    w.at("source", |w| w.reference(source, Kind::Object));
                }
                w.at("to", |w| w.reference(to, Kind::Either));
                // The recipients of the damage each read their share of a division.
                w.amounting = Amounting::Shared;
                w.at("amount", |w| w.amount(amount));
                if let Some(excess) = excess {
                    w.uses("Effect", "DealDamage.Excess");
                    if let Some(to) = &excess.to {
                        w.at("excess", |w| w.at("to", |w| w.reference(to, Kind::Either)));
                    }
                    if let Some(name) = &excess.bind {
                        w.at("excess", |w| w.at("as", |w| w.bind(name, Kind::Either)));
                        w.scope.numbers.insert(name.clone());
                    }
                }
            }
            // "You and that player each gain that much life": one player named twice gains once, twice as much.
            Effect::GainLife {
                who: Ref::Union(parts),
                amount,
            } if parts.len() > 1 => {
                w.at("who", |w| {
                    for part in parts {
                        w.reference(part, Kind::Player);
                    }
                });
                w.at("amount", |w| w.amount(amount));
            }
            Effect::GainLife { who, amount } | Effect::LoseLife { who, amount } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("amount", |w| w.amount(amount));
            }
            Effect::AddMana {
                who,
                mana,
                times,
                only,
                lasts,
                when_spent,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                // Mana read from one player's game (their commander, their lands) is added for one player only.
                if matches!(who, Ref::EachPlayer | Ref::Opponents)
                    && let Some(tag) = fix19_per_player(mana)
                {
                    w.uses("Effect", &format!("AddMana.{tag}.Players"));
                }
                if only.iter().any(|on| matches!(on, SpendOn::Spell(f) | SpendOn::Ability(f) | SpendOn::Uncounterable(f) if f.types.iter().any(|t| f.without.contains(t)))) {
                    w.problem("a restriction names a card type it also excludes");
                }
                if SpendOn::riders(only).next().is_some() {
                    w.problem("a rider on the mana is its `when_spent`, not a use of `only`: nothing sets it off there");
                }
                if only.iter().any(SpendOn::restricts) {
                    w.uses("Effect", "AddMana.Restricted");
                }
                if SpendOn::enters_bonuses(only).next().is_some() {
                    w.uses("Effect", "AddMana.Enters");
                }
                if SpendOn::uncounterable(only).next().is_some() {
                    w.uses("Effect", "AddMana.Uncounterable");
                }
                if !lasts.is_step() {
                    w.uses("Effect", "AddMana.Lasts");
                }
                if let Some(rider) = when_spent {
                    w.at("when_spent", |w| w.rider(who, rider));
                }
                w.at("mana", |w| w.produce(mana));
                w.at("times", |w| w.amount(times));
            }
            Effect::PutCounters { on, count, counter, by } => {
                if let Some(by) = by {
                    w.uses("Effect", "PutCounters.By");
                    w.at("by", |w| w.reference(by, Kind::Player));
                }
                // A loyalty or +1/+1 counter never goes on a player, nor energy on a permanent (CR 122.1).
                let holder = if counter.held_by_players() {
                    Kind::Player
                } else {
                    Kind::Object
                };
                w.at("on", |w| w.reference(on, holder));
                w.amounting = Amounting::Shared;
                w.at("count", |w| w.amount(count));
            }
            Effect::RemoveCounters { from, count, .. } => {
                w.at("from", |w| w.reference(from, Kind::Either));
                w.at("count", |w| w.amount(count));
            }
            Effect::RemoveAllCounters { from, .. } => w.at("from", |w| w.reference(from, Kind::Either)),
            Effect::R6701RemoveAmong { from, bind } => {
                w.at("from", |w| w.reference(from, Kind::Either));
                w.at("as", |w| w.bind(bind, Kind::Either));
                w.scope.numbers.insert(bind.clone());
            }
            Effect::RepeatEach {
                over,
                bind,
                effects,
            } => w.repeat_each(over, bind, effects),
            Effect::Revive { who, life, draw } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("life", |w| w.amount(life));
                w.at("draw", |w| w.amount(draw));
            }
            Effect::SetLife { who, amount } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("amount", |w| w.amount(amount));
            }
            Effect::ExchangeLife { who, with } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("with", |w| w.reference(with, Kind::Player));
            }
            Effect::ExchangeLifeWithToughness { who, what } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::RemoveDamage { what } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::RepeatWhile {
                condition,
                effects,
                most,
                times,
                at_least_once,
                ask,
            } => {
                w.repeat_while(condition, effects, *most, *at_least_once, ask.as_ref());
                if let Some(times) = times {
                    w.at("times", |w| w.amount(times));
                }
            }
            Effect::SeparatePiles {
                who,
                what,
                chooser,
                chosen_as,
                rest_as,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("chooser", |w| w.reference(chooser, Kind::Player));
                w.at("as", |w| w.bind(chosen_as, Kind::Object));
                w.at("rest_as", |w| w.bind(rest_as, Kind::Object));
            }
            Effect::RollDice {
                who,
                sides,
                dice,
                choose,
                plus,
                highest,
                results,
                count,
            } => {
                if let Some(highest) = highest {
                    w.at("highest", |w| w.amount(highest));
                    if count.is_some() {
                        w.problem("a roll keeping the highest of one die each has no count of dice");
                    }
                }
                w.roll_dice(who, *sides, (*dice, *choose), plus, results);
                if let Some(count) = count {
                    w.uses("RollDice", "Count");
                    w.at("count", |w| w.amount(count));
                    if *dice != 1 || *choose || !plus.is_zero() || !results.is_empty() {
                        w.problem("a roll of a number of dice worked out has no other dice, choice, addition or table");
                    }
                }
            }
            Effect::FlipCoin {
                who,
                win,
                lose,
                won_as,
                count,
                until,
                ..
            } => {
                w.flip_coin(who, win, lose);
                if let Some(count) = count {
                    w.at("count", |w| w.amount(count));
                    if *until || won_as.is_none() || !(win.is_empty() && lose.is_empty()) {
                        w.problem("count goes with won_as alone, and no win, lose or until");
                    }
                }
                if let Some(bind) = won_as {
                    w.at("won_as", |w| w.bind(bind, Kind::Either));
                    w.scope.numbers.insert(bind.clone());
                }
            }
            Effect::Clash {
                who,
                win,
                lose,
                with,
                ..
            } => {
                if let Some(with) = with {
                    w.at("with", |w| w.reference(with, Kind::Player));
                }
                w.w9b_clash(who, win, lose);
            }
            Effect::VillainousChoice {
                who, first, second, ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.effect_list("first", first, false);
                w.effect_list("second", second, false);
            }
            Effect::Either { first, second } => {
                w.effect_list("first", first, false);
                w.effect_list("second", second, false);
            }
            Effect::OneOf { who, options } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if !(2..=crate::effect::MOST_OPTIONS).contains(&options.len()) {
                    w.problem("a choice of lists has two to eight options");
                }
                for option in options {
                    w.effect_list("options", option, false);
                }
            }
            Effect::Vote {
                options,
                secret,
                bind,
                tally,
                up_to,
            } => {
                if *up_to {
                    w.uses("Effect", "Vote.R115UpTo");
                    if matches!(options, VoteFor::Named(_)) {
                        w.problem("only a vote on players or objects may be left blank");
                    }
                }
                w.vote(options, *secret, bind.as_deref(), tally.as_deref());
            }
            Effect::BidLife {
                who,
                start,
                bind,
                winner,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(start) = start {
                    w.at("start", |w| w.amount(start));
                }
                if bind == winner {
                    w.problem("the high bid and the high bidder have names of their own");
                }
                w.at("as", |w| w.bind(bind, Kind::Value));
                w.at("winner", |w| w.bind(winner, Kind::Player));
            }
            Effect::ChooseWords {
                who, words, about, ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(about) = about {
                    w.uses("Effect", "ChooseWords.About");
                    w.at("about", |w| w.reference(about, Kind::Player));
                }
                if words.len() < 2 {
                    w.problem("a choice of words has at least two words");
                }
                for word in words {
                    w.at("words", |w| w.bind(word, Kind::Player));
                }
            }
            Effect::ChooseObjectsSecretly { who, from, bind } => {
                w.at("who", |w| match who {
                    // "you and target opponent each secretly choose"
                    Ref::Union(parts) if parts.len() > 1 => {
                        for part in parts {
                            w.reference(part, Kind::Player);
                        }
                    }
                    who => w.reference(who, Kind::Player),
                });
                w.at("from", |w| w.reference(from, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::ChooseNumbers {
                who,
                min,
                max,
                bind,
                highest,
                lowest,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("min", |w| w.amount(min));
                if let Some(max) = max {
                    w.at("max", |w| w.amount(max));
                }
                if bind == highest || bind == lowest || highest == lowest {
                    w.problem("the highest number and the players of each end have names of their own");
                }
                w.at("as", |w| w.bind(bind, Kind::Value));
                w.at("highest", |w| w.bind(highest, Kind::Player));
                w.at("lowest", |w| w.bind(lowest, Kind::Player));
            }
            Effect::MultiplyCounters { on, factor, .. } => {
                w.at("on", |w| w.reference(on, Kind::Either));
                if *factor < 2 {
                    w.problem("a factor below two multiplies the counters by nothing");
                }
            }
            Effect::PutCountersOf {
                on,
                of,
                each,
                put,
                per_kind,
                absent_only,
                by,
                ..
            } => {
                if let Some(by) = by {
                    w.uses("Effect", "PutCountersOf.R115By");
                    w.at("by", |w| w.reference(by, Kind::Player));
                }
                if *put && *of != Ref::Triggering {
                    w.problem("the counters a triggering event put are read from `Triggering`");
                }
                if *absent_only {
                    w.uses("Effect", "PutCountersOf.AbsentOnly");
                }
                if *per_kind == Some(crate::effect::PerKind::Cle2OnOneOfThem) {
                    w.uses("Effect", "PutCountersOf.Cle2OnOneOfThem");
                }
                if per_kind.is_some() && each.is_none() {
                    w.problem("a choice for each kind puts `each` counters, one for \"another\"");
                }
                if *per_kind == Some(crate::effect::PerKind::May) {
                    w.uses("Effect", "PutCountersOf.May");
                }
                w.at("on", |w| w.reference(on, Kind::Either));
                w.at("of", |w| w.reference(of, Kind::Either));
                if let Some(each) = each {
                    w.at("each", |w| w.amount(each));
                }
            }
            Effect::R117AnotherOfKind { on } => w.at("on", |w| w.reference(on, Kind::Object)),
            Effect::PutRandomCounter { on, among } => {
                w.at("on", |w| w.reference(on, Kind::Object));
                if among.len() < 2 {
                    w.problem("a counter chosen at random is chosen among two or more kinds");
                }
            }
            Effect::SpellEntersWith { spell, count, .. } => {
                w.at("spell", |w| w.reference(spell, Kind::Object));
                w.at("count", |w| w.amount(count));
            }
            Effect::MoveCounters {
                from, to, count, ..
            } => {
                w.at("from", |w| w.reference(from, Kind::Object));
                w.at("to", |w| w.reference(to, Kind::Object));
                w.at("count", |w| w.amount(count));
            }
            Effect::R110MoveEachKindMissing { from, to } | Effect::R110MoveOneOrMore { from, to } => {
                w.at("from", |w| w.reference(from, Kind::Object));
                w.at("to", |w| w.reference(to, Kind::Object));
            }
            Effect::R6602CreateAttached {
                who,
                token,
                to,
                bind,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("token", |w| w.token(token));
                w.at("to", |w| w.reference(to, Kind::Either));
                if let Some(name) = bind {
                    w.bind(name, Kind::Object);
                }
            }
            Effect::CreateToken {
                who,
                token,
                count,
                against,
                blocking,
                bind,
                ..
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("token", |w| w.token(token));
                w.at("count", |w| w.amount(count));
                if let Some(against) = against {
                    w.at("against", |w| w.reference(against, Kind::Either));
                }
                if let Some(blocking) = blocking {
                    w.at("blocking", |w| w.reference(blocking, Kind::Object));
                }
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Object));
                }
                // A token that copies an object waits for the copy effects.
                if matches!(token, TokenRef::CopyOf { .. }) {
                    w.uses("Effect", "CreateToken.Copy");
                }
            }
            Effect::CopySpell {
                what,
                count,
                except,
                each_target,
                each_player,
                ..
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("count", |w| w.amount(count));
                w.copy_exceptions_new_object(except);
                if let Some(selector) = each_target {
                    if !count.is_one() {
                        w.problem("a copy for each other target is one copy for each, with no count of its own");
                    }
                    w.at("each_target", |w| w.selector(selector));
                }
                if *each_player {
                    if each_target.is_none() {
                        w.problem("a copy for each other player is a copy for each other target");
                    }
                    w.uses("CopySpell", "EachPlayer");
                }
            }
            Effect::ChangeTargets {
                what,
                to,
                onto,
                r115_who,
            } => {
                if let Some(who) = r115_who {
                    w.uses("ChangeTargets", "R115Who");
                    w.at("r115_who", |w| w.reference(who, Kind::Player));
                }
                w.at("what", |w| w.reference(what, Kind::Object));
                if *to == NewTargets::Random {
                    w.uses("NewTargets", "Random");
                }
                if *to == NewTargets::R113RandomNotYours {
                    w.uses("NewTargets", "R113RandomNotYours");
                }
                match (to, onto) {
                    (NewTargets::One | NewTargets::Another, Some(onto)) => {
                        w.at("onto", |w| w.reference(onto, Kind::Object));
                    }
                    (NewTargets::One, None) => {
                        w.problem("a change of one target names the object it changes to");
                    }
                    (_, Some(_)) => {
                        w.problem("only a change of the target or of one names the object it changes to");
                    }
                    (_, None) => {}
                }
            }
            Effect::CopyAbility {
                what,
                count,
                each_target,
                each_player,
                ..
            } => {
                if *each_player {
                    if each_target.is_none() {
                        w.problem("a copy for each other player is a copy for each other target");
                    }
                    w.uses("CopyAbility", "EachPlayer");
                }
                if *what == Ref::Triggering && w.event.iter().flatten().any(|event| event.ability) {
                    w.problem("the ability that was activated or triggered is the `Dealer` of its event");
                }
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("count", |w| w.amount(count));
                if let Some(selector) = each_target {
                    if !count.is_one() {
                        w.problem("a copy for each other target is one copy for each, with no count of its own");
                    }
                    w.uses("CopyAbility", "EachTarget");
                    w.at("each_target", |w| w.selector(selector));
                }
            }
            Effect::BecomeCopy {
                what,
                of,
                except,
                duration,
            } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("of", |w| w.reference(of, Kind::Object));
                w.copy_exceptions(except);
                // A copy that ends otherwise than with the turn or never is a capability of its own.
                if !matches!(duration, Duration::UntilEndOfTurn | Duration::Forever) {
                    w.uses("Copy", &format!("Duration.{}", tag_of(duration)));
                }
            }
            Effect::Continuous {
                affected,
                mods,
                duration,
            } => {
                w.at("affected", |w| w.reference(affected, Kind::Object));
                let effect_grant = std::mem::replace(&mut w.r6701_effect_grant, true);
                w.at("mods", |w| w.mods(mods));
                w.r6701_effect_grant = effect_grant;
                if *duration == Duration::WhileYouControlSource {
                    w.uses("Duration", "WhileYouControlSource");
                }
                if matches!(duration, Duration::WhileHasCounter(_)) {
                    w.uses("Duration", "WhileHasCounter");
                }
                if *duration == Duration::WhileEnchanted {
                    w.uses("Duration", "WhileEnchanted");
                }
                if *duration == Duration::WhileTapped {
                    w.uses("Duration", "WhileTapped");
                }
                if *duration == Duration::UntilItsControllersNextUntapStep {
                    w.uses("Duration", "UntilItsControllersNextUntapStep");
                }
                w.r109_that_combat(duration);
                if let Duration::WhileMonarch(who) = duration {
                    w.uses("Duration", "WhileMonarch");
                    w.at("duration", |w| w.reference(who, Kind::Player));
                }
                if let Duration::R113While(condition) = duration {
                    w.uses("Duration", "R113While");
                    // The condition reads each object of the effect as `Affected`, as the changes of a static ability do.
                    let in_static = std::mem::replace(&mut w.scope.in_static, true);
                    w.at("duration", |w| w.condition(condition));
                    w.scope.in_static = in_static;
                }
                if let Duration::R6112bWhileAttached(by) = duration {
                    w.uses("Duration", "R6112bWhileAttached");
                    w.at("duration", |w| w.reference(by, Kind::Object));
                }
                if *duration == Duration::WhileSourceTapped {
                    w.uses("Duration", "WhileSourceTapped");
                }
                if *duration == Duration::WhileSourceAttached {
                    w.problem("only a copy effect lasts while its source stays attached");
                }
                if *duration == Duration::WhileYouControlSourceTapped {
                    w.uses("Duration", "WhileYouControlSourceTapped");
                }
                if *duration == Duration::Ce7UntilSourceLeaves {
                    w.uses("Duration", "Ce7UntilSourceLeaves");
                }
                if matches!(duration, Duration::UntilPaid(_)) {
                    w.uses("Duration", "UntilPaid");
                }
                if *duration == Duration::UntilCastFromExile {
                    w.uses("Duration", "UntilCastFromExile");
                }
                if *duration == Duration::NextUntapStep && mods.as_slice() != [Modification::DoesntUntap] {
                    w.problem(C7_UNTAP_ONLY);
                }
                if *duration == Duration::DuringItsControllersNextTurn {
                    w.uses("Duration", "DuringItsControllersNextTurn");
                }
                if matches!(
                    duration,
                    Duration::UntilTheirNextTurn | Duration::R113UntilTheirNextEndStep
                ) {
                    w.problem(R5514_THEIR_TURN_ONE_PLAYER);
                }
                if *duration == Duration::UntilItsControllersNextCombatEnds {
                    w.problem(R5502_COMBAT_ONLY);
                }
            }
            Effect::R111KeepChosen(name) | Effect::R112NoteChosen(name) => w.chosen_as(name),
            Effect::R110ChooseSecretly(secret) => {
                if matches!(secret, crate::effect::R110Secret::CreatureType(types) if types.len() < 2) {
                    w.problem("a secret choice of creature types offers two or more");
                }
            }
            Effect::R6401PassControl { what, .. } => {
                w.at("what", |w| w.selector(what));
            }
            Effect::R1084ToDifferentOpponents { what } => {
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::R6702CountersPerVote { tally, .. } => {
                w.at("tally", |w| w.reference(&Ref::Bound(tally.clone()), Kind::Either));
            }
            Effect::DivideDamage {
                who,
                source,
                among,
                amount,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(source) = source {
                    w.at("source", |w| w.reference(source, Kind::Object));
                }
                w.at("among", |w| w.reference(among, Kind::Object));
                w.at("amount", |w| w.amount(amount));
            }
            Effect::R6702Distribute { among, count, .. } => {
                w.at("among", |w| w.reference(among, Kind::Object));
                w.at("count", |w| w.amount(count));
            }
            Effect::ExchangeControl { what, duration } => {
                if matches!(
                    duration,
                    Duration::WhileEnchanted
                        | Duration::WhileTapped
                        | Duration::WhileMonarch(_)
                        | Duration::R113While(_)
                        | Duration::UntilItsControllersNextUntapStep
                ) {
                    w.uses("Exchange", &format!("Duration.{}", tag_of(duration)));
                }
                if matches!(duration, Duration::WhileHasCounter(_)) {
                    w.problem(COUNTER_DURATION_ONLY);
                }
                if matches!(duration, Duration::UntilPaid(_)) {
                    w.problem(E15G_PAID_ONLY);
                }
                if matches!(
                    duration,
                    Duration::UntilTheirNextTurn | Duration::R113UntilTheirNextEndStep
                ) {
                    w.problem(R5514_THEIR_TURN_ONE_PLAYER);
                }
                w.at("what", |w| {
                    for (at, one) in what.iter().enumerate() {
                        w.at(at.to_string(), |w| w.reference(one, Kind::Object));
                    }
                });
                if !matches!(what.len(), 1 | 2) {
                    w.problem(W6E_EXCHANGE_PAIR);
                }
                if *duration == Duration::WhileYouControlSource {
                    w.uses("Duration", "WhileYouControlSource");
                }
                if *duration == Duration::WhileYouControlSourceTapped {
                    w.uses("Exchange", "Duration.WhileYouControlSourceTapped");
                }
                if *duration == Duration::Ce7UntilSourceLeaves {
                    w.uses("Exchange", "Duration.Ce7UntilSourceLeaves");
                }
                if *duration == Duration::NextUntapStep {
                    w.problem(C7_UNTAP_ONLY);
                }
                if *duration == Duration::DuringItsControllersNextTurn {
                    w.problem(L294_TURN_ONLY);
                }
                if *duration == Duration::UntilTurnSkipped {
                    w.problem(SKIP_ONLY);
                }
                if *duration == Duration::Clread17UntilExilesAnother {
                    w.problem(CLREAD17_PLAY_ONLY);
                }
                if matches!(duration, Duration::UntilSkipped | Duration::UntilSkippedThisTurn | Duration::TheirNextTurn) {
                    w.problem(RMT3_SKIP_ONLY);
                }
                if matches!(duration, Duration::R611WhileOnTop(_)) {
                    w.problem(R611_RULE_ONLY);
                }
                if *duration == Duration::UntilCastFromExile {
                    w.problem(E17A_CAST_ONLY);
                }
            }
            Effect::Rule { rule, duration } => w.at("rule", |w| {
                w.r109_that_combat(duration);
                if matches!(
                    duration,
                    Duration::WhileEnchanted
                        | Duration::WhileTapped
                        | Duration::WhileMonarch(_)
                        | Duration::R113While(_)
                        | Duration::UntilItsControllersNextUntapStep
                ) {
                    w.uses("Rule", &format!("Duration.{}", tag_of(duration)));
                }
                if matches!(duration, Duration::WhileHasCounter(_)) {
                    w.problem(COUNTER_DURATION_ONLY);
                }
                if matches!(duration, Duration::UntilPaid(_)) {
                    w.problem(E15G_PAID_ONLY);
                }
                if let Duration::R611WhileOnTop(card) = duration {
                    w.uses("Rule", "Duration.R611WhileOnTop");
                    w.at("duration", |w| w.reference(card, Kind::Object));
                }
                if *duration == Duration::UntilTheirNextTurn {
                    w.uses("Rule", "Duration.UntilTheirNextTurn");
                    if crate::r5514_players::r5514_rule_player(rule).is_none() {
                        w.problem(R5514_THEIR_TURN_ONE_PLAYER);
                    }
                }
                if *duration == Duration::R113UntilTheirNextEndStep {
                    w.uses("Rule", "Duration.R113UntilTheirNextEndStep");
                    if crate::r5514_players::r113_permitted_player(rule).is_none() {
                        w.problem(R5514_THEIR_TURN_ONE_PLAYER);
                    }
                }
                w.rule(rule);
                // A rule ends when the layers give its source to another player (`RuleEffect::is_active`).
                if *duration == Duration::WhileYouControlSource {
                    w.uses("Rule", "Duration.WhileYouControlSource");
                }
                if *duration == Duration::WhileSourceTapped {
                    w.uses("Rule", "Duration.WhileSourceTapped");
                }
                if *duration == Duration::WhileYouControlSourceTapped {
                    w.uses("Rule", "Duration.WhileYouControlSourceTapped");
                }
                if *duration == Duration::Ce7UntilSourceLeaves {
                    w.uses("Rule", "Duration.Ce7UntilSourceLeaves");
                }
                if *duration == Duration::UntilCastFromExile {
                    w.problem(E17A_CAST_ONLY);
                }
                // An untap limit lasts through the next untap step of the players it limits ("creatures don't untap
                // during target player's next untap step").
                if *duration == Duration::NextUntapStep && !matches!(rule, GameRule::UntapLimit { .. }) {
                    w.problem(C7_UNTAP_ONLY);
                }
                let attack_at = matches!(rule, GameRule::MustAttackAt { .. });
                if *duration == Duration::DuringItsControllersNextTurn && !attack_at {
                    w.problem(L294_TURN_ONLY);
                }
                if *duration == Duration::UntilItsControllersNextCombatEnds {
                    w.uses("Rule", "Duration.UntilItsControllersNextCombatEnds");
                    if !matches!(rule, GameRule::MustAttack(_)) {
                        w.problem(R5502_COMBAT_ONLY);
                    }
                }
                if *duration == Duration::Clread17UntilExilesAnother {
                    w.uses("Rule", "Duration.Clread17UntilExilesAnother");
                    if !matches!(rule, GameRule::MayCast(permission) if permission.only.is_some()) {
                        w.problem(CLREAD17_PLAY_ONLY);
                    }
                }
                if *duration == Duration::UntilTurnSkipped && !matches!(rule, GameRule::Cant { action: Prohibited::SkipTurn, .. }) {
                    w.problem(SKIP_ONLY);
                }
                if matches!(duration, Duration::UntilSkipped | Duration::UntilSkippedThisTurn | Duration::TheirNextTurn)
                    && !matches!(
                        rule,
                        GameRule::Cant {
                            action: Prohibited::SkipStep(_) | Prohibited::SkipCombat,
                            ..
                        }
                    )
                    // "can't cast instant or sorcery spells during that player's next turn" (Azor), and a requirement
                    // to attack a planeswalker through that turn; "During your next turn, you may play that card".
                    && !(*duration == Duration::TheirNextTurn
                        && (attack_at
                            || matches!(rule, GameRule::MayCast(_))
                            || matches!(
                                rule,
                                GameRule::Cant {
                                    action: Prohibited::Cast { .. } | Prohibited::R118Attack { .. },
                                    ..
                                }
                            )))
                {
                    w.problem(RMT3_SKIP_ONLY);
                }
                if attack_at
                    && !matches!(
                        duration,
                        Duration::TheirNextTurn | Duration::DuringItsControllersNextTurn
                    )
                {
                    w.problem("a requirement to attack a planeswalker lasts through a player's next turn");
                }
                if matches!(rule, GameRule::CanBeCommander) {
                    w.problem("a card can be a commander by a static ability, not by an effect");
                }
                if matches!(rule, GameRule::Draft(_)) {
                    w.problem("a card follows a draft rule by a static ability, not by an effect");
                }
                if matches!(
                    rule,
                    GameRule::CantSpendMana
                        | GameRule::SpendOnlyFrom(_)
                        | GameRule::R112SpendOnlyFromWay { .. }
                ) {
                    w.problem("a spell is cast without mana by a static ability of its own, not by an effect");
                }
                if matches!(rule, GameRule::CantBeCopied) {
                    w.problem("a spell can't be copied by a static ability of its own, not by an effect");
                }
                if matches!(rule, GameRule::KeepsDamage) {
                    w.problem("a permanent keeps its damage by a static ability of its own, not by an effect");
                }
                if matches!(rule, GameRule::TaxAsLife(_)) {
                    w.problem("a commander tax is paid as life by a static ability of its own, not by an effect");
                }
                if matches!(rule, GameRule::CountsAsNamed(_)) {
                    w.problem("a card counts as another name by a static ability of its own, not by an effect");
                }
                if matches!(
                    rule,
                    GameRule::AnyNumberInDeck | GameRule::UpToInDeck(_) | GameRule::R116Rulebreaker(_)
                ) {
                    w.problem("a deck holds more than one of a card by a static ability, not by an effect");
                }
                if matches!(rule, GameRule::CountersRemain) {
                    w.problem("counters remain on a card by a static ability, not by an effect");
                }
            }),
            Effect::EndTurn
            | Effect::R117EndCombat
            | Effect::R112NoteManaSpent
            | Effect::R110RemovePutThisWay { .. }
            | Effect::R110AddCombatAfterFirst
            | Effect::AuraSwap
            | Effect::R6501RedistributeLife
            | Effect::StillResolves
            | Effect::Rephase
            | Effect::AddStep { .. }
            | Effect::Forget { .. }
            | Effect::R115SkipStep { .. }
            | Effect::DrawGame {}
            | Effect::Crewed { .. }
            | Effect::BecomeDayNight { .. }
            | Effect::Planechase { .. } => {}
            Effect::BecomeLevel { level } => {
                if *level < 2 {
                    w.problem("a Class starts at level 1 and gains level 2 or more");
                }
            }
            Effect::Regenerate { what, then } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                if !then.is_empty() {
                    w.uses("Regenerate", "then");
                    let when = crate::effect::regenerates(what);
                    let outer = w.delayed_event(&when);
                    let saved = std::mem::replace(&mut w.scope.in_trigger, true);
                    w.effect_list("then", then, false);
                    w.scope.in_trigger = saved;
                    w.event = outer;
                }
            }
            Effect::R116Assimilate { what } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::RemoveFromCombat { what, .. } | Effect::R6400Block { what, .. }
            | Effect::R115ExchangeBlocks { what }
            | Effect::R115ExchangeBlockers { what } => {
                w.at("what", |w| w.reference(what, Kind::Object));
            }
            Effect::BecomeBlocked { what } => w.at("what", |w| w.reference(what, Kind::Object)),
            Effect::R115JoinBlock { what, blocking } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("blocking", |w| w.reference(blocking, Kind::Object));
            }
            Effect::LoseUnspentMana { who } => w.at("who", |w| w.reference(who, Kind::Player)),
            Effect::R119ActivateLandMana { who } => {
                w.at("who", |w| w.reference(who, Kind::Player));
            }
            Effect::R119DrainMana { from } => w.at("from", |w| w.reference(from, Kind::Player)),
            Effect::R120ChooseEachColor {
                who,
                colors_of,
                from,
                bind,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("colors_of", |w| w.selector(colors_of));
                w.at("from", |w| w.reference(from, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::R119BindSpliced { of, bind } => {
                w.at("of", |w| w.reference(of, Kind::Object));
                w.at("as", |w| w.bind(bind, Kind::Object));
            }
            Effect::PutBeneathTop { what, below } => {
                w.at("what", |w| w.reference(what, Kind::Object));
                w.at("below", |w| w.amount(below));
            }
            Effect::Shield {
                when,
                by,
                duration,
            } => {
                if matches!(duration, Duration::WhileHasCounter(_)) {
                    w.problem(COUNTER_DURATION_ONLY);
                }
                if matches!(duration, Duration::UntilPaid(_)) {
                    w.problem(E15G_PAID_ONLY);
                }
                if *duration == Duration::WhileYouControlSource {
                    w.uses("Shield", "Duration.WhileYouControlSource");
                }
                if *duration == Duration::WhileSourceTapped {
                    w.uses("Shield", "Duration.WhileSourceTapped");
                }
                if *duration == Duration::WhileYouControlSourceTapped {
                    w.uses("Shield", "Duration.WhileYouControlSourceTapped");
                }
                if *duration == Duration::Ce7UntilSourceLeaves {
                    w.uses("Shield", "Duration.Ce7UntilSourceLeaves");
                }
                if *duration == Duration::NextUntapStep {
                    w.problem(C7_UNTAP_ONLY);
                }
                if *duration == Duration::DuringItsControllersNextTurn {
                    w.problem(L294_TURN_ONLY);
                }
                if *duration == Duration::UntilTurnSkipped {
                    w.problem(SKIP_ONLY);
                }
                if *duration == Duration::Clread17UntilExilesAnother {
                    w.problem(CLREAD17_PLAY_ONLY);
                }
                if matches!(duration, Duration::UntilSkipped | Duration::UntilSkippedThisTurn | Duration::TheirNextTurn) {
                    w.problem(RMT3_SKIP_ONLY);
                }
                if matches!(duration, Duration::R611WhileOnTop(_)) {
                    w.problem(R611_RULE_ONLY);
                }
                if *duration == Duration::UntilCastFromExile {
                    w.problem(E17A_CAST_ONLY);
                }
                w.at("when", |w| w.replace_when(when));
                w.at("by", |w| w.replace_by(when, by));
                // The engine plays the shields of `ShieldShape` alone; any other waits.
                if ShieldShape::of(when, by).is_none() {
                    w.uses("Effect", &format!("Shield.{}", tag_of(when)));
                }
            }
            Effect::DelayedTrigger {
                when,
                effects,
                targets,
                unless_paid,
                ..
            } if !targets.is_empty() => {
                w.unless_paid(unless_paid.as_ref());
                w.at("when", |w| w.trigger_pattern(when));
                // Targets of its own, as a reflexive trigger has: its effects name them and see the bound names.
                let mut inner = Scope::new(targets, true);
                inner.names.clone_from(&w.scope.names);
                inner.numbers.clone_from(&w.scope.numbers);
                inner.dealer = true;
                let saved = std::mem::replace(&mut w.scope, inner);
                let outer = w.delayed_event(when);
                w.body_checks(targets, effects, true);
                w.event = outer;
                w.scope = saved;
            }
            Effect::DelayedTrigger {
                when,
                effects,
                intervening_if,
                unless_paid,
                ..
            } => {
                w.unless_paid(unless_paid.as_ref());
                w.at("when", |w| w.trigger_pattern(when));
                let outer = w.delayed_event(when);
                let saved = std::mem::replace(&mut w.scope.in_trigger, true);
                // A delayed trigger on a block or on damage names the one who did it, as any triggered ability does.
                let dealer = std::mem::replace(&mut w.scope.dealer, true);
                if let Some(condition) = intervening_if {
                    w.at("intervening_if", |w| w.condition(condition));
                }
                // The trigger it leaves behind remembers the X of the spell or ability that sets it up; one on another
                // spell being cast reads the X that spell was cast with instead ("when you next cast a spell with {X}").
                let reads_cast = casts_another_spell(when);
                let saved_x = (w.x_now, w.x_free);
                if reads_cast {
                    w.x_now = true;
                    w.x_free = true;
                }
                w.effect_list("effects", effects, false);
                (w.x_now, w.x_free) = saved_x;
                w.scope.dealer = dealer;
                w.scope.in_trigger = saved;
                w.event = outer;
            }
            Effect::Reflexive {
                targets,
                effects,
                condition,
            } => {
                // The trigger has targets of its own and sees the names this resolution has bound.
                let mut inner = Scope::new(targets, true);
                inner.names.clone_from(&w.scope.names);
                inner.numbers.clone_from(&w.scope.numbers);
                let saved = std::mem::replace(&mut w.scope, inner);
                if let Some(condition) = condition {
                    w.at("if", |w| w.condition(condition));
                }
                w.body_checks(targets, effects, true);
                w.scope = saved;
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => {
                if w.after == After::Effect {
                    w.after = After::Condition;
                }
                w.at("condition", |w| w.condition(condition));
                if w.after == After::Condition {
                    w.after = After::Effect;
                }
                w.effect_list("then", then, false);
                w.effect_list("otherwise", otherwise, false);
            }
            Effect::Together { effects } => w.effect_list("effects", effects, false),
            Effect::May { who, effects, bind } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.effect_list("effects", effects, false);
                if let Some(name) = bind {
                    w.at("as", |w| w.bind(name, Kind::Player));
                }
            }
            Effect::PayAnyTimes {
                who,
                cost,
                most,
                bind,
            } => {
                if *most == Some(0) {
                    w.at("most", |w| w.problem("a cost paid up to no times is not paid"));
                }
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("cost", |w| w.c6_eg_paid_cost(cost, who));
                if let Some(bind) = bind {
                    w.at("as", |w| w.bind(bind, Kind::Either));
                    w.scope.numbers.insert(bind.clone());
                }
                if cost
                    .0
                    .iter()
                    .any(|item| matches!(item, CostItem::SacrificeSelf | CostItem::ExileSelf))
                {
                    w.problem("a cost paid any number of times cannot take its source");
                }
            }
            Effect::Pay {
                who,
                cost,
                times,
                paid,
                unpaid,
            } => {
                w.at("who", |w| w.reference(who, Kind::Player));
                let (saved, saved_now) = (w.x_free, w.x_now);
                w.x_free |= announces_x(cost);
                // The X of a part of the payment is the one its payer announces as it resolves.
                w.x_now |= announces_x(cost);
                w.r281_paying = *times == Amount::one()
                    && matches!(cost.0.as_slice(), [CostItem::OneOf(_)]);
                w.r306_paying = true;
                w.r5511_resolving_cost = true;
                w.at("cost", |w| w.c6_eg_paid_cost(cost, who));
                w.r5511_resolving_cost = false;
                w.r306_paying = false;
                w.r281_paying = false;
                (w.x_free, w.x_now) = (saved, saved_now);
                w.at("times", |w| w.amount(times));
                w.payment_of_the_source(cost);
                // The source is lost once: the engine refuses a cost that loses it more than one time over.
                if *times != Amount::one()
                    && cost
                        .0
                        .iter()
                        .any(|item| matches!(item, CostItem::SacrificeSelf | CostItem::ExileSelf))
                {
                    w.uses("Effect", "Pay.Times.SourceLeaves");
                }
                w.c11f_paid_x(cost, paid);
                w.effect_list("unpaid", unpaid, false);
            }
            Effect::Modal {
                choose,
                who,
                modes,
                repeat,
                at_random,
                different_players,
                none_or_most,
                once_each_turn,
                once_ever,
                all_if,
                mode_costs,
                extra_mode_cost,
                pawprints,
            } => {
                w.modal(choose, modes, *repeat, only_effect);
                w.r302_pawprints(pawprints, choose, modes.len());
                if *none_or_most {
                    w.uses("Effect", "Modal.NoneOrMost");
                    if choose.fixed_min() != Some(0) || choose.max.is_none() || *repeat {
                        w.problem("none or the most is a choice of up to a number of modes, each once");
                    }
                }
                if *different_players {
                    w.uses("Effect", "Modal.DifferentPlayers");
                    if *repeat {
                        w.problem("a mode chosen twice cannot target a different player each time");
                    }
                }
                if !who.is_you() {
                    w.uses("Effect", "Modal.Who");
                    w.at("who", |w| w.reference(who, Kind::Player));
                    if *at_random {
                        w.problem("a pick at random is made by no player");
                    }
                }
                w.mode_costs(mode_costs, extra_mode_cost.as_ref(), modes.len());
                w.modal_flags(choose, *repeat, *at_random, (*once_each_turn, *once_ever));
                if let Some(condition) = all_if {
                    w.uses("Effect", "Modal.AllIf");
                    w.at("all_if", |w| w.condition(condition));
                    if *at_random || *repeat {
                        w.problem("every mode under a condition cannot be a pick at random or repeat");
                    }
                }
            }
        });
    }

    /// The pawprints of the modes: one number of at least one for each mode or none, under a fixed most to take.
    fn r302_pawprints(&mut self, pawprints: &[u32], choose: &Bounds, modes: usize) {
        if pawprints.is_empty() {
            return;
        }
        self.uses("Effect", "Modal.Pawprints");
        if pawprints.len() != modes {
            self.problem("a modal effect with pawprints has a number of them for each mode");
        }
        if pawprints.contains(&0) {
            self.problem("a mode takes at least one pawprint");
        }
        if !matches!(choose.max, Some(Amount::Fixed(_))) {
            self.problem("the pawprints of the modes are taken from a fixed most");
        }
    }

    /// The costs of the modes: one for each mode or none, and an extra cost needs a choice of more than one mode.
    fn mode_costs(&mut self, costs: &[Cost], extra: Option<&Cost>, modes: usize) {
        if !costs.is_empty() {
            self.uses("Effect", "Modal.ModeCosts");
            if costs.len() != modes {
                self.problem("a modal effect with mode costs has one cost for each mode");
            }
            for (i, cost) in costs.iter().enumerate() {
                self.at(format!("mode_costs[{i}]"), |w| w.cost(cost));
            }
        }
        if let Some(cost) = extra {
            self.uses("Effect", "Modal.ExtraModeCost");
            self.at("extra_mode_cost", |w| w.cost(cost));
        }
    }

    /// A pick at random chooses a fixed number of modes, none twice; each flag is a primitive of its own.
    fn modal_flags(&mut self, choose: &Bounds, repeat: bool, at_random: bool, once: (bool, bool)) {
        let (once_each_turn, once_ever) = once;
        if at_random {
            self.uses("Effect", "Modal.AtRandom");
            let fixed = choose.max.as_ref() == Some(&choose.min)
                && matches!(choose.min, Amount::Fixed(count) if count >= 1);
            if !fixed || repeat {
                self.problem("a pick at random chooses a fixed number of modes, none twice");
            }
        }
        if once_each_turn {
            self.uses("Effect", "Modal.OnceEachTurn");
            if repeat {
                self.problem("a mode chosen once each turn cannot repeat");
            }
        }
        if once_ever {
            self.uses("Effect", "Modal.OnceEver");
            if repeat || once_each_turn {
                self.problem("a mode chosen once ever cannot repeat or be chosen once each turn");
            }
        }
    }

    fn modal(&mut self, choose: &Bounds, modes: &[Mode], repeat: bool, only_effect: bool) {
        if !only_effect {
            self.problem("`Modal` must be the only effect of its ability");
        }
        if modes.len() < 2 {
            self.problem("a modal ability needs at least two modes");
        }
        self.at("choose", |w| w.bounds(choose));
        let limit = choose.max.as_ref().and_then(most_of);
        if !repeat && limit.is_some_and(|n| n > i64::try_from(modes.len()).unwrap_or(i64::MAX)) {
            self.problem("chooses more modes than there are");
        }
        for (i, mode) in modes.iter().enumerate() {
            self.at(format!("modes[{i}]"), |w| {
                let in_trigger = w.scope.in_trigger;
                // A mode sees the names bound before it, as a reflexive trigger's modes see its resolution's.
                let mut inner = Scope::new(&mode.targets, in_trigger);
                inner.names.clone_from(&w.scope.names);
                inner.numbers.clone_from(&w.scope.numbers);
                let saved = std::mem::replace(&mut w.scope, inner);
                w.body_checks(&mode.targets, &mode.effects, false);
                w.scope = saved;
            });
        }
    }

    /// Walks target specifications and effects in the current scope and checks every target is used.
    fn body_checks(&mut self, targets: &[TargetSpec], effects: &[Effect], top: bool) {
        for (i, spec) in targets.iter().enumerate() {
            self.at(format!("targets[{i}]"), |w| w.target_spec(spec));
        }
        self.effect_list("effects", effects, top);
        for (index, spec) in targets.iter().enumerate() {
            // A player judged as the ability is activated decides whether it can be activated, whatever the steps name.
            let judged = matches!(spec.what, Targetable::Clread23AsChosen(_));
            if !judged && !self.scope.used.contains(&index) {
                self.at(format!("targets[{index}]"), |w| {
                    w.problem(format!("target {index} is never used"));
                });
            }
        }
    }

    fn body(&mut self, targets: &[TargetSpec], effects: &[Effect], in_trigger: bool) {
        self.scope = Scope::new(targets, in_trigger);
        if effects.is_empty() {
            self.at("effects", |w| w.problem("needs at least one effect"));
        }
        if matches!(effects, [Effect::Modal { .. }]) && !targets.is_empty() {
            self.at("targets", |w| {
                w.problem("a modal ability keeps its targets in the modes, not beside them");
            });
        }
        self.body_checks(targets, effects, true);
    }

    /// How often, when and from where an ability works are rules of their own, so an engine that has not got
    /// them does not run the ability, whatever else it runs.
    fn where_and_how_often(&mut self, ability: &Ability) {
        if matches!(
            ability,
            Ability::Activated {
                timing: Timing::Sorcery,
                ..
            }
        ) {
            self.uses("Ability", "Sorcery");
        }
        if matches!(
            ability,
            Ability::Activated {
                condition: Some(_),
                ..
            }
        ) {
            self.uses("Ability", "Condition");
        }
        if matches!(ability, Ability::Activated { by, .. } if !by.is_controller()) {
            self.uses("Ability", "By");
        }
        let (limit, from) = match ability {
            Ability::Activated { limit, from, .. } | Ability::Triggered { limit, from, .. } => {
                (limit.is_some(), !from.is_battlefield())
            }
            Ability::Static { from, .. } | Ability::Replacement { from, .. } => {
                (false, !from.is_battlefield())
            }
            // A spell that can't be countered says so from the stack, which every spell is on.
            Ability::Rule { from, .. } => (
                false,
                !matches!(from, ZoneKind::Battlefield | ZoneKind::Stack),
            ),
            _ => (false, false),
        };
        if limit {
            self.uses("Ability", "Limit");
        }
        if let Ability::Activated {
            limit: Some(crate::ability::Limit::PowerUp),
            ..
        } = ability
        {
            self.uses("Limit", "PowerUp");
        }
        // The limit counted as a choice is done needs a triggered ability whose first step is that choice.
        let counted_done = match ability {
            Ability::Triggered {
                limit: Some(Limit::OncePerTurnDone),
                effects,
                ..
            } => Limit::done_once(effects) != Limit::OncePerTurnDone,
            Ability::Activated { limit, .. } => *limit == Some(Limit::OncePerTurnDone),
            _ => false,
        };
        if counted_done {
            self.problem("\"do this only once each turn\" counts a first step that is a choice");
        }
        if clread14_asks_spell_of_a_permanent(ability) {
            self.problem("a permanent that entered is no spell to ask `CastFrom` of; `WasCast` reads how it was cast");
        }
        if clread14_hides_mana(ability) {
            self.problem("a choice between two additions of mana is `Instead` of one `AddMana`, or the ability uses the stack");
        }
        if from {
            self.uses("Ability", "From");
            // A mana ability from another zone is activated at priority.
            if ability.is_mana_ability() {
                self.uses("Ability", "ManaAbility.From");
            }
        }
    }

    /// A static ability: who it affects, what it does, when, and from where.
    fn static_ability(
        &mut self,
        affected: &Ref,
        mods: &[Modification],
        condition: Option<&Condition>,
        defining: bool,
        from: ZoneKind,
    ) {
        self.scope = Scope::new(&[], false);
        // A keyword a player has is given to the player: "You have hexproof."
        let kind = if gives_player_keywords(affected, mods) {
            Kind::Player
        } else if r305c_players_and_objects(affected, mods) {
            Kind::Either
        } else {
            Kind::Object
        };
        self.at("affected", |w| w.reference(affected, kind));
        // The layers change permanents, and the source of this one is not on the battlefield.
        if !from.is_battlefield() && !matches!(affected, Ref::Each(_)) {
            self.at("affected", |w| {
                w.problem(
                    "a static ability that works from another zone affects the objects a selector names",
                );
            });
        }
        self.scope.in_static = true;
        self.r6701_spell_grant = names_spells(affected) || r111_names_cards_elsewhere(affected);
        self.at("mods", |w| w.mods(mods));
        self.r6701_spell_grant = false;
        if matches!(affected, Ref::Each(_)) && mods.iter().any(rul6_counts_beside_the_source) {
            self.misbound.insert(
                "Static: `Other` is other than the source; \"for each other\" counts beside `Affected`"
                    .to_owned(),
            );
        }
        if names_spells(affected) {
            self.spell_keywords(mods);
        }
        if mods.iter().any(|m| {
            matches!(
                m,
                Modification::AddProtectionFromChosenColor
                    | Modification::AddProtectionFromChosenCardType
                    | Modification::SetColorsChosen(_)
                    | Modification::SetLandTypesChosen(_)
                    | Modification::SetCreatureTypesChosen(_)
                    | Modification::AddCreatureTypeChosen(_)
                    | Modification::AddLandTypeChosen(_)
                    | Modification::ChangeTextChosen { .. }
                    | Modification::ChangeTextChosenTo { .. }
                    | Modification::R612ExchangeTextBoxes
            )
        }) {
            self.at("mods", |w| {
                w.problem("a colour or card type is chosen as an effect begins, so only a `Continuous` effect adds protection from it");
            });
        }
        if let Some(condition) = condition {
            self.at("condition", |w| w.condition(condition));
        }
        self.scope.in_static = false;
        if defining {
            self.defining(
                affected,
                mods,
                condition
                    .as_ref()
                    .is_some_and(|held| !not_on_battlefield(held)),
                from,
            );
        } else if self.nested == self.own_depth
            && *affected == Ref::This
            && condition.is_none()
            && from == ZoneKind::Battlefield
            && mods.iter().any(fixes_itself)
        {
            self.misbound.insert(
                "Static: it defines a characteristic of the card in every zone (`defining`)"
                    .to_owned(),
            );
        }
    }

    /// A static ability that names spells ("Artifact spells you cast have convoke") gives only the keywords that help
    /// pay for a spell or an alternative cost (blitz, `ways`), since the engine reads no other keyword a spell is given.
    fn spell_keywords(&mut self, mods: &[Modification]) {
        self.uses("Ability", "Static.SpellKeywords");
        let helps = |m: &Modification| {
            matches!(
                m,
                Modification::AddKeyword(
                    Keyword::Convoke | Keyword::Improvise | Keyword::Delve | Keyword::Affinity(_)
                )
            ) || matches!(m, Modification::AddKeyword(Keyword::Blitz(_)))
                || matches!(m, Modification::GrantAbility(granted) if matches!(**granted, Ability::AltCast { .. }))
        };
        if !mods.iter().all(helps) {
            self.at("mods", |w| {
                w.problem(
                    "a spell is given only convoke, improvise, delve, affinity or blitz by a static ability",
                );
            });
        }
    }

    /// An activated ability: its cost, the zone it is activated from, "activate only if" and what it does.
    fn activated_ability(
        &mut self,
        cost: &Cost,
        from: ZoneKind,
        condition: Option<&Condition>,
        targets: &[TargetSpec],
        effects: &[Effect],
    ) {
        let paid = std::mem::replace(&mut self.pays_objects, picks(cost));
        let removes = cost
            .0
            .iter()
            .filter_map(|item| match item {
                CostItem::RemoveCounters {
                    counter: Some(counter),
                    from: None,
                    ..
                } => Some(counter.clone()),
                // The permanent that gives the ability is named as the only one the counters come from.
                CostItem::RemoveCountersAmong {
                    counter: Some(counter),
                    from,
                    ..
                } if from.0 == [Pred::Is(Ref::Granter)] => Some(counter.clone()),
                _ => None,
            })
            .collect();
        let outer = std::mem::replace(&mut self.ep29_removes, removes);
        // The X a part of the cost counts is the one the ability announces.
        // A die rolled as a cost sets the X (`CostItem::R114RollDie`).
        self.x_free = cost.has_x()
            || cost.0.iter().any(r6602_discard_by_x)
            || cost.0.iter().any(cle_sacrifice_by_x)
            || cost
                .0
                .iter()
                .any(|item| matches!(item, CostItem::R114RollDie(_)));
        self.x_now = self.x_free;
        self.activated_cost = true;
        // The targets are chosen before the total cost is worked out (CR 601.2c, 601.2f): an X the text defines may read
        // them ("X is twice the mana value of that spell").
        let outer_scope = std::mem::replace(&mut self.scope, Scope::new(targets, false));
        self.at("cost", |w| w.cost(cost));
        self.scope = outer_scope;
        self.at("from", |w| w.activated_zone(cost, from));
        self.activated_cost = false;
        if let Some(condition) = condition {
            // It is judged as the ability is activated, before any target is chosen.
            self.scope = Scope::new(&[], false);
            self.at("condition", |w| w.condition(condition));
        }
        self.x_free = cost.has_x()
            || cost.0.iter().any(r6602_discard_by_x)
            || cost.0.iter().any(cle_sacrifice_by_x)
            || cost
                .0
                .iter()
                .any(|item| matches!(item, CostItem::R114RollDie(_)));
        // An `{X}` of the mana and a part that counts X are asked as the ability is announced.
        if has_x_mana(cost) {
            self.uses("Cost", "Mana.X");
        }
        self.x_now = self.x_free;
        self.body(targets, effects, false);
        self.pays_objects = paid;
        self.ep29_removes = outer;
    }

    /// A loyalty ability: a `-X` cost is asked as the ability is announced, and the effects read it.
    fn loyalty_ability(&mut self, cost: LoyaltyCost, targets: &[TargetSpec], effects: &[Effect]) {
        if cost == LoyaltyCost::MinusX {
            self.uses("Cost", "Loyalty.X");
            self.x_free = true;
            self.x_now = true;
        }
        self.body(targets, effects, false);
    }

    /// A cost modifier: fixed mana changes the cost as many times as `per` counts, over the spells `applies_to`
    /// selects; its own target counts read the targets of the spell ability beside it.
    fn cost_modifier(
        &mut self,
        applies_to: &Selector,
        mana: &crate::mana::ManaCostX,
        per: &Amount,
        condition: Option<&Condition>,
    ) {
        if mana.has_x() {
            self.problem(
                "a cost modifier changes the cost by fixed mana, repeated by `per`, not by an {X}",
            );
        }
        let specs = self.spell_targets.clone();
        self.scope = Scope::new(&specs, false);
        self.at("applies_to", |w| w.selector(applies_to));
        // A spell's modifier of its own cost reads the X it announces ("costs {2} less for each counter removed this
        // way"), since the total cost is worked out after X (CR 601.2f).
        let own = self.nested == 0 && applies_to.0.as_slice() == [Pred::This];
        let now = self.x_now || own;
        let saved = std::mem::replace(&mut self.x_now, now);
        // Another permanent's modifier counts for the spell being cast, which `Affected` names ("its controller").
        self.scope.in_static = !own;
        self.at("per", |w| w.amount(per));
        self.scope.in_static = false;
        self.x_now = saved;
        if let Some(condition) = condition {
            self.at("condition", |w| w.condition(condition));
        }
    }

    /// The engine activates a mana ability of the shape `mana_shape` reads at priority (the plain one is its own
    /// primitive, a Treasure's needs no more than its parts); one of any other shape (a mana cost, a limit, mixed mana)
    /// waits for its own task.
    fn mana_ability(&mut self, ability: &Ability) {
        if ability.is_mana_ability() && plain_mana_ability(ability).is_none() {
            match mana_shape(ability) {
                Some(shape) if shape.is_simple() => {}
                Some(_) => self.uses("Ability", "ManaAbility.Complex"),
                None => self.uses("Ability", "ManaAbility.Other"),
            }
        }
    }

    // One arm for each kind of ability.
    #[allow(clippy::too_many_lines)]
    /// A sticker of a sheet: a name sticker has words, and an ability sticker an ability that is checked as any other.
    fn sticker(&mut self, sticker: &crate::ability::Sticker) {
        match sticker {
            crate::ability::Sticker::Name { words, .. } => {
                if words.trim().is_empty() {
                    self.problem("a name sticker needs words");
                }
            }
            crate::ability::Sticker::Ability { ability, .. } => {
                if matches!(**ability, Ability::Sticker(_) | Ability::Manual { .. }) {
                    self.problem("an ability sticker carries an ability the engine runs");
                }
                self.at("ability", |w| w.ability(ability));
            }
            crate::ability::Sticker::PowerToughness { .. } | crate::ability::Sticker::Art {} => {}
        }
    }

    #[allow(clippy::too_many_lines)]
    fn ability(&mut self, ability: &Ability) {
        let tag = tag_of(ability);
        if !matches!(ability, Ability::Keyword(_)) {
            self.uses("Ability", &tag);
        }
        self.mana_ability(ability);
        self.where_and_how_often(ability);
        let saved_x = self.x_free;
        let saved_now = std::mem::replace(&mut self.x_now, false);
        self.at(tag, |w| match ability {
            Ability::Spell { targets, effects } => {
                // The spell has the X of its own cost; one that another ability grants or a token carries has none.
                w.x_now = w.nested == 0;
                // A madness, foretell or freerunning cost with `{X}` gives the spell its X.
                w.x_free |= w.nested == 0 && w.r283_keyword_x;
                w.body(targets, effects, false);
            }
            Ability::Loyalty {
                cost,
                condition,
                targets,
                effects,
            } => {
                if let Some(condition) = condition {
                    w.uses("Ability", "Loyalty.Condition");
                    w.at("condition", |w| w.condition(condition));
                }
                w.loyalty_ability(*cost, targets, effects);
            }
            Ability::Activated {
                cost,
                targets,
                effects,
                from,
                condition,
                ..
            } => w.activated_ability(cost, *from, condition.as_ref(), targets, effects),
            Ability::Triggered {
                when,
                intervening_if,
                targets,
                effects,
                ..
            } => {
                w.scope = Scope::new(&[], true);
                w.at("when", |w| w.trigger_when(when));
                let outer = w.event.replace(binds(when));
                // The permanent remembers the X of the spell it came from for its own enters trigger (CR 107.3m); a
                // trigger on a spell being cast reads the X that spell was cast with, which another card's trigger
                // finds in a spell whose cost this card does not print.
                w.x_now = enters_itself(when) || casts_a_spell(when) || w6c_reads_cost_x(when);
                // "When you cycle this card", "when this creature becomes monstrous": the X of that cost, when the face prints one.
                w.x_free |= casts_another_spell(when) || (w6c_reads_cost_x(when) && w.w6c_cost_x);
                if let Some(condition) = intervening_if {
                    w.at("if", |w| w.condition(condition));
                }
                let left = std::mem::replace(&mut w.mp5_left, mp5_leaves_itself(when));
                w.body(
                    targets,
                    effects,
                    !matches!(when, TriggerPattern::State { .. }),
                );
                w.mp5_left = left;
                w.event = outer;
            }
            Ability::Static {
                affected,
                mods,
                condition,
                defining,
                from,
            } => w.static_ability(affected, mods, condition.as_ref(), *defining, *from),
            Ability::Rule {
                rule,
                condition,
                from,
            } => w.rule_ability(rule, condition.as_ref(), *from),
            Ability::Replacement {
                when,
                by,
                condition,
                ..
            } => {
                w.scope = Scope::new(&[], false);
                w.at("when", |w| w.replace_when(when));
                // A permanent entering as its spell resolves has the X the spell was cast with (CR 107.3m).
                w.x_now =
                    matches!(when, ReplaceWhen::Enters { what } if what.0.contains(&Pred::This));
                w.at("by", |w| w.replace_by(when, by));
                w.not_next_damage(by);
                if matches!(by, ReplaceBy::NextBatch(_)) {
                    w.problem("only a shield is used up by its next batch");
                }
                if let Some(condition) = condition {
                    w.at("condition", |w| w.condition(condition));
                }
            }
            modifier @ Ability::CostModifier { .. } => w.e14e_cost_modifier(modifier),
            Ability::AdditionalCost {
                cost,
                required,
                repeatable,
            } => {
                if *repeatable && *required {
                    w.problem(
                        "only a cost the caster may pay is paid any number of times".to_owned(),
                    );
                }
                w.additional_cost(cost, *required);
            }
            Ability::FreeCast { condition, cost } => {
                w.w14c_free_cast(condition.as_ref(), cost.as_ref());
            }
            alt @ Ability::AltCast { .. } => w.alt_cast(alt),
            Ability::FreeActivation { condition, .. }
            | Ability::InstantActivation { condition, .. } => {
                if let Some(condition) = condition {
                    w.at("condition", |w| w.condition(condition));
                }
            }
            Ability::CastOnly { condition } => w.w17c_cast_only(condition),
            Ability::CantTargetAsCast { what } => {
                w.uses("Ability", "CantTargetAsCast");
                w.at("what", |w| w.selector(what));
            }
            Ability::OpeningHand | Ability::OpeningHandWith { .. } => {}
            Ability::CircleColors(_) => w.uses("Ability", "CircleColors"),
            Ability::R115MulliganExile => w.uses("Ability", "R115MulliganExile"),
            Ability::R120DiscardAnyTime => w.uses("Ability", "R120DiscardAnyTime"),
            Ability::Sticker(sticker) => w.sticker(sticker),
            Ability::OpeningReveal {
                when,
                effects,
                only_if,
            } => w.opening_reveal(when, effects, only_if.as_ref()),
            Ability::Keyword(keyword) => w.keyword_ability(keyword),
            Ability::Manual { reason, span } => {
                if reason.trim().is_empty() {
                    w.problem("a clause left to the table needs a reason");
                }
                if span.start >= span.end {
                    w.problem("the span is empty or backwards");
                }
            }
        });
        self.x_free = saved_x;
        self.x_now = saved_now;
    }

    /// A rule that makes creatures block an attacker names both; one that ignores hexproof names who targets, and the
    /// permanents, the players or both it covers.
    fn targeting_rule(&mut self, rule: &GameRule) {
        let (by, what, players) = match rule {
            GameRule::MustBlockAttacker { who, attacker } => {
                self.at("who", |w| w.reference(who, Kind::Object));
                self.at("attacker", |w| w.reference(attacker, Kind::Object));
                return;
            }
            GameRule::IgnoreHexproof {
                by, what, players, ..
            } => (by, what.as_ref(), players.as_ref()),
            _ => return,
        };
        self.at("by", |w| w.reference(by, Kind::Player));
        if let Some(what) = what {
            self.at("what", |w| w.reference(what, Kind::Object));
        }
        if let Some(players) = players {
            self.at("players", |w| w.reference(players, Kind::Player));
        }
        if what.is_none() && players.is_none() {
            self.problem("a rule that ignores hexproof names permanents, players or both");
        }
    }

    /// A rule of the game names what it is about: players or objects, and for the one that triggers again the event that
    /// causes the trigger, which is judged without a target, a triggering event or a name bound earlier.
    #[allow(clippy::too_many_lines)]
    fn rule(&mut self, rule: &GameRule) {
        let tag = tag_of(rule);
        self.uses("Rule", &tag);
        if let GameRule::SpendManaAs {
            spend_as: crate::modify::SpendAs::ColorlessAsAnyColor,
            ..
        } = rule
        {
            self.problem("only a permission to cast lets colorless mana pay as any color");
        }
        match rule {
            GameRule::DamageCantBePrevented { source, .. } => {
                self.at(tag, |w| w.at("source", |w| w.selector(source)));
            }
            GameRule::R110SacrificeTax {
                spells,
                abilities,
                sacrifice,
                ..
            } => self.at(tag, |w| {
                if let Some(spells) = spells {
                    w.at("spells", |w| w.selector(spells));
                }
                if let Some(abilities) = abilities {
                    w.at("abilities", |w| w.selector(abilities));
                }
                w.at("sacrifice", |w| w.selector(sacrifice));
            }),
            GameRule::PayToIgnore(cost) => {
                if cost.has_x() {
                    self.problem("`PayToIgnore` costs no {X}");
                }
            }
            GameRule::PayToIgnoreBy { payer, cost } => {
                self.at("payer", |w| w.reference(payer, Kind::Player));
                self.at("cost", |w| w.cost(cost));
            }
            GameRule::R114PayToDo { cost, effects } => {
                if cost.has_x() {
                    self.problem("`R114PayToDo` costs no {X}");
                }
                self.effect_list("effects", effects, false);
            }
            GameRule::PowerUpAgain(which) => {
                self.at(tag, |w| w.selector(which));
            }
            GameRule::FlipOrStayTapped { who, what } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.selector(what));
            }),
            GameRule::R6400ChoosesBlocks { chooser, whose } => self.at(tag, |w| {
                w.at("chooser", |w| w.reference(chooser, Kind::Player));
                w.at("whose", |w| w.reference(whose, Kind::Player));
            }),
            GameRule::R6097ColorlessDamage(source) => {
                self.at(tag, |w| w.at("source", |w| w.selector(source)));
            }
            GameRule::R6400ChoosesVotes { chooser }
            | GameRule::R5081ChoosesAttackers { chooser } => self.at(tag, |w| {
                w.at("chooser", |w| w.reference(chooser, Kind::Player));
            }),
            GameRule::R6500CounterCap { what, .. } => self.at(tag, |w| {
                w.at("what", |w| w.reference(what, Kind::Object));
            }),
            GameRule::MustAttack(who)
            | GameRule::R6600AdaptsFresh(who)
            | GameRule::MustBlock(who)
            | GameRule::CantBeCountered(who)
            | GameRule::CantBeRegenerated(who)
            | GameRule::DamageStaysOn(who)
            | GameRule::DamageStaysFrom(who)
            | GameRule::Combat { who, .. } => {
                if let GameRule::Combat {
                    quirk: crate::modify::CombatQuirk::AttackIfAnyAttacks(among),
                    ..
                } = rule
                {
                    self.uses("Rule", "Combat.AttackIfAnyAttacks");
                    self.at(tag.clone(), |w| w.at("among", |w| w.selector(among)));
                }
                if let GameRule::Combat {
                    quirk: crate::modify::CombatQuirk::MustBeBlockedByOne(blockers),
                    ..
                } = rule
                {
                    self.uses("Rule", "Combat.MustBeBlockedByOne");
                    self.at(tag.clone(), |w| w.at("blockers", |w| w.selector(blockers)));
                }
                if let GameRule::Combat {
                    quirk: crate::modify::CombatQuirk::R6001MustBeBlockedByAtLeast(count),
                    ..
                } = rule
                {
                    self.uses("Rule", "Combat.R6001MustBeBlockedByAtLeast");
                    if *count < 2 {
                        self.problem(
                            "\"must be blocked by N or more creatures\" needs N of 2 or more",
                        );
                    }
                }
                if let GameRule::Combat { quirk, .. } = rule
                    && let Some(key) = crate::modify::r109_quirk_key(quirk)
                {
                    self.uses("Rule", key);
                }
                self.at(tag, |w| w.reference(who, Kind::Object));
            }
            GameRule::MustBlockAttacker { .. } | GameRule::IgnoreHexproof { .. } => {
                self.at(tag, |w| w.targeting_rule(rule));
            }
            GameRule::MustAttackAt { who, of, at } => self.at(tag, |w| {
                if who.is_none() && of.is_none() {
                    w.problem("a requirement to attack names creatures or players");
                }
                if let Some(who) = who {
                    w.at("who", |w| w.reference(who, Kind::Object));
                }
                if let Some(of) = of {
                    w.at("of", |w| w.reference(of, Kind::Player));
                }
                w.at("at", |w| w.reference(at, Kind::Object));
            }),
            GameRule::MustAttackPlayers { who, players }
            | GameRule::R6702MustAttackOneOf { who, players } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Object));
                w.at("players", |w| w.reference(players, Kind::Player));
            }),
            GameRule::MustAttackWithOne { who, at } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                if let Some(at) = at {
                    w.at("at", |w| match at.as_ref() {
                        Ref::Union(parts) => {
                            for part in parts {
                                if !matches!(part, Ref::Each(_)) {
                                    w.reference(part, Kind::Player);
                                }
                            }
                        }
                        other => w.reference(other, Kind::Player),
                    });
                }
            }),
            GameRule::AttackTax {
                who,
                attackers,
                mana,
                life,
                per,
                cost,
                ..
            } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("cost", |w| r6400_combat_cost(w, cost));
                w.at("attackers", |w| w.selector(attackers));
                w.at("per", |w| w.amount(per));
                if mana.rest().symbols().is_empty()
                    && !mana.has_x()
                    && *life == 0
                    && cost.is_empty()
                {
                    w.problem("an attack tax costs mana, life, other costs or a mix");
                }
                if mana.has_x() {
                    w.at("mana", |w| {
                        w.problem("an attack tax is fixed mana, repeated by `per`, not an {X}");
                    });
                }
            }),
            GameRule::R6601AttackTaxPerCounter {
                who,
                attackers,
                mana,
                ..
            } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("attackers", |w| w.selector(attackers));
                if mana.rest().symbols().is_empty() || mana.has_x() {
                    w.at("mana", |w| {
                        w.problem("a tax per counter is fixed mana, paid once for each counter");
                    });
                }
            }),
            GameRule::BlockTax {
                blockers,
                attackers,
                mana,
                life,
                per,
                cost,
            } => self.at(tag, |w| {
                w.at("blockers", |w| w.selector(blockers));
                w.at("cost", |w| r6400_combat_cost(w, cost));
                w.at("attackers", |w| w.selector(attackers));
                w.at("per", |w| w.amount(per));
                if mana.rest().symbols().is_empty()
                    && !mana.has_x()
                    && *life == 0
                    && cost.is_empty()
                {
                    w.problem("a block tax costs mana, life, other costs or a mix");
                }
                if mana.has_x() {
                    w.at("mana", |w| {
                        w.problem("a block tax is fixed mana, repeated by `per`, not an {X}");
                    });
                }
            }),
            GameRule::AttackLimitAt { most, at } => self.at(tag, |w| {
                if *most == 0 {
                    w.problem("a limit on a declaration lets at least one creature in");
                }
                if !matches!(at, Ref::You | Ref::This) {
                    w.at("at", |w| {
                        w.problem("a limit on the attacks protects you or this planeswalker");
                    });
                }
            }),
            GameRule::BlockLimitEach { most, who } => self.at(tag, |w| {
                if *most == 0 {
                    w.problem("a limit on a declaration lets at least one creature in");
                }
                w.at("who", |w| w.reference(who, Kind::Player));
            }),
            GameRule::AttackLimit(most) | GameRule::BlockLimit(most) => {
                if *most == 0 {
                    self.at(tag, |w| {
                        w.problem("a limit on a declaration lets at least one creature in");
                    });
                }
            }
            GameRule::CantGainLife(who)
            | GameRule::CantLoseLife(who)
            | GameRule::NoLifeLossFromDamage(who)
            | GameRule::LifeFloor { who, .. }
            | GameRule::RadiationGainsLife(who)
            | GameRule::LifeTotalCantChange(who)
            | GameRule::CostColorsDrawn(who)
            | GameRule::NoCommanderTax(who)
            | GameRule::CantDraw(who)
            | GameRule::DrawFromBottom(who)
            | GameRule::CantSearch(who)
            | GameRule::OwnSpellsCantSearch(who)
            | GameRule::SearchTop { who, .. }
            | GameRule::VoteAgain(who)
            | GameRule::ExtraVote(who)
            | GameRule::SkipExtraTurns(who)
            | GameRule::FlipTwoCoins(who)
            | GameRule::FlipOrExiled(who)
            | GameRule::FlipOrNoLifeGain(who)
            | GameRule::SameNameLimit { who, .. }
            | GameRule::R6700FirstFlipsHeads(who)
            | GameRule::R6700VillainousAgain(who)
            | GameRule::ExtraDie(who)
            | GameRule::R706IgnoreChosen(who)
            | GameRule::R706Reroll { who, .. }
            | GameRule::ExtraPlanarDie(who)
            | GameRule::PlaneswalkLookTwo(who)
            | GameRule::KeepUnspentMana { who, .. }
            | GameRule::UnspentManaBecomes { who, .. }
            | GameRule::DrawLimit { who, .. }
            | GameRule::PayLifeForMana { who, .. }
            | GameRule::R111SpendColorAs { who, .. }
            | GameRule::OpponentsCantMakeSacrifice(who)
            | GameRule::OpponentsCantMakeDiscardOrSacrifice(who)
            | GameRule::SpendManaAs {
                who,
                spells: None,
                abilities: None,
                ..
            }
            | GameRule::RevealTop(who)
            | GameRule::RevealHand(who)
            | GameRule::LookAtTopAnyTime(who)
            | GameRule::SkipDrawStep(who)
            | GameRule::R6007ExhaustAgain(who)
            | GameRule::R122CascadeLand(who)
            | GameRule::R6500ZeroLoyaltyStays(who)
            | GameRule::NoMaxHandSize(who)
            | GameRule::LoyaltyTwice(who)
            | GameRule::R6600LoyaltyOnceMore(who)
            | GameRule::BoastTwice(who)
            | GameRule::R111RevealDraws(who)
            | GameRule::LoyaltyAnyTime(who)
            | GameRule::LoyaltyCostsMore { who, .. } => {
                self.at(tag, |w| w.reference(who, Kind::Player));
            }
            GameRule::LookAtTopOfAnyTime { who, whose } => self.at(tag, |w| {
                w.reference(who, Kind::Player);
                w.reference(whose, Kind::Player);
            }),
            GameRule::R119PlaysRevealed { who, card } => self.at(tag, |w| {
                w.reference(who, Kind::Player);
                w.reference(card, Kind::Object);
            }),
            GameRule::EchoRather(cost) => self.at(tag, |w| w.cost(cost)),
            GameRule::R113ExchangeRoll { who, sides, .. } => self.at(tag, |w| {
                w.reference(who, Kind::Player);
                if *sides < 2 {
                    w.problem("an exchange of a die's result names dice of two or more faces");
                }
            }),
            GameRule::R6402ChangeRoll { who, pay, by, .. } => self.at(tag, |w| {
                w.reference(who, Kind::Player);
                if *by == 0 {
                    w.problem("a change of a die's result changes it by at least 1");
                }
                if matches!(pay, crate::modify::R6402RollPay::Life(0)) {
                    w.problem("a change of a die's result paid with life pays at least 1");
                }
            }),
            GameRule::R114StickerKicker { who, spells, cost } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("spells", |w| w.selector(spells));
                if cost.0.is_empty() || cost.has_x() {
                    w.problem("sticker kicker costs a fixed amount");
                }
                w.at("cost", |w| w.cost(cost));
            }),
            GameRule::R6012fPayAnyAmount { who, spells } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("spells", |w| w.selector(spells));
            }),
            GameRule::UntapRemovesCounters(_) => self.at(tag, |_| {}),
            GameRule::MayCast(permission) => self.at(tag, |w| w.cast_permission(permission)),
            GameRule::LookAtExiled { who, what, only } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.selector(what));
                if let Some(only) = only {
                    w.at("only", |w| w.reference(only, Kind::Object));
                }
            }),
            GameRule::LookAtFaceDown { who, what } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.selector(what));
            }),
            GameRule::AdditionalLandPlays { who, count } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("count", |w| w.amount(count));
                if matches!(count, Amount::Fixed(n) if *n < 1) {
                    w.problem("an additional land play is at least one");
                }
            }),
            GameRule::PlayersHave { who, keyword } => self.at(tag, |w| {
                w.reference(who, Kind::Player);
                w.keyword(keyword);
            }),
            GameRule::R6603LoyaltyAgain(times) => {
                if *times == 0 {
                    self.at(tag, |w| w.problem("more activations are at least one"));
                }
            }
            GameRule::CanBeCommander
            | GameRule::AnyNumberInDeck
            | GameRule::Draft(_)
            | GameRule::ReverseTurnOrder
            | GameRule::R509BlockPiles
            | GameRule::P170aSectorBlocks
            | GameRule::AttackOnlyNearest(_)
            | GameRule::DamageAsWither
            | GameRule::ManaBurn
            | GameRule::CantBeCopied
            | GameRule::KeepsDamage
            | GameRule::CantSpendMana
            | GameRule::Flagbearers
            | GameRule::RevealFirstDraw { .. }
            | GameRule::SpendOnlyFrom(_)
            | GameRule::R112SpendOnlyFromWay { .. }
            | GameRule::R113NoteExiledManaValue
            | GameRule::P158LoyaltyTwiceThis => {}
            GameRule::R605TapOthersLands { who, .. } => self.reference(who, Kind::Player),
            GameRule::R111PlotFromLibraryTop(what) | GameRule::R111CastWayFrom { what, .. } => {
                self.selector(what);
            }
            GameRule::R112SpellsGain { what, .. } => self.selector(what),
            GameRule::R6018PlotLess(less) => {
                if *less == 0 {
                    self.at(tag, |w| {
                        w.problem("a plot cost reduction takes at least {1} off");
                    });
                }
            }
            GameRule::TaxAsLife(life) => {
                if *life == 0 {
                    self.at(tag, |w| {
                        w.problem("a commander tax paid as life costs at least 1 life a cast");
                    });
                }
            }
            GameRule::R7011CastWhileSearching => self.at(tag, |_| {}),
            GameRule::CountsAsNamed(name) => {
                if name.trim().is_empty() {
                    self.at(tag, |w| w.problem("a card counts as a card with a name"));
                }
            }
            GameRule::R116Rulebreaker(text) => {
                if text.trim().is_empty() || text.ends_with('.') {
                    self.at(tag, |w| {
                        w.problem("a deck allowance is the sentence without its final period");
                    });
                }
            }
            GameRule::UpToInDeck(most) => {
                if *most < 2 {
                    self.at(tag, |w| w.problem("a deck rule allows at least two copies"));
                }
            }
            GameRule::GraveyardCardsUntargetable
            | GameRule::CantLoseGame { .. }
            | GameRule::CantCastSpells { .. }
            | GameRule::ToughnessAssignsDamage(_)
            | GameRule::LethalByPower(_)
            | GameRule::DevotionIncreased { .. }
            | GameRule::DamageAsInfect(_)
            | GameRule::VentureLimit { .. }
            | GameRule::CountersRemain => self.w17b_rule(&tag, rule),
            GameRule::AttackAsThoughHasteAt(who) => {
                self.at(tag, |w| w.reference(who, Kind::Player));
            }
            GameRule::Cant { who, action } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Either));
                w.cant_action(action);
            }),
            GameRule::TriggerAgain { .. }
            | GameRule::ControlSearches(_)
            | GameRule::ExileFound(_)
            | GameRule::NoLegendRule(_)
            | GameRule::Ce6OthersGraveyardsAsOwn(_)
            | GameRule::NoLegendRuleFor(_)
            | GameRule::AbilitiesAsThoughHaste(_)
            | GameRule::Clread13LoyaltyAnyTimeOf(_)
            | GameRule::MaxHandSize { .. }
            | GameRule::HandSizeChange { .. }
            | GameRule::NextSpell { .. }
            | GameRule::SpellCost { .. }
            | GameRule::SpendManaAs {
                spells: Some(_), ..
            }
            | GameRule::SpendManaAs {
                abilities: Some(_), ..
            }
            | GameRule::PayLifeForOneSymbol { .. }
            | GameRule::MayCastRather { .. }
            | GameRule::ManaProduced { .. }
            | GameRule::UntapDuring { .. }
            | GameRule::UntapLimit { .. }
            | GameRule::R112UntapChosenType(_)
            | GameRule::Ce7DrawDuring(_) => self.rule_option(&tag, rule),
        }
    }

    /// A next spell put elsewhere as it resolves goes to a hand or exile (`SpellBenefit::R6503Resolves`).
    fn r109_next_spell_benefit(&mut self, benefit: &crate::modify::SpellBenefit) {
        let crate::modify::SpellBenefit::R6503Resolves(by) = benefit else {
            return;
        };
        self.uses("SpellBenefit", "R6503Resolves");
        if !matches!(
            by,
            ReplaceBy::MoveTo(crate::refs::ZoneKind::Hand | crate::refs::ZoneKind::Exile)
        ) {
            self.problem("a spell as it resolves goes to a hand or exile instead");
        }
    }

    /// Mana spent another way on abilities alone, or alone on those `given` to their permanent.
    fn spends_on_abilities(&mut self, given: bool) {
        self.uses("Rule", "SpendManaAs.AbilitiesOnly");
        if given {
            self.uses("Rule", "SpendManaAs.Given");
        }
    }

    /// The rules that set an option of the game: who they apply to, what they select and the size they set.
    fn rule_option(&mut self, tag: &str, rule: &GameRule) {
        match rule {
            GameRule::TriggerAgain { cause, source } => {
                let saved = std::mem::replace(&mut self.scope, Scope::new(&[], false));
                self.at(tag, |w| {
                    if let Some(cause) = cause {
                        w.at("cause", |w| w.trigger_pattern(cause));
                    }
                    if let Some(source) = source {
                        w.at("source", |w| w.selector(source));
                    }
                });
                self.scope = saved;
            }
            GameRule::NoLegendRule(who)
            | GameRule::Ce6OthersGraveyardsAsOwn(who)
            | GameRule::ControlSearches(who)
            | GameRule::ExileFound(who) => self.at(tag, |w| w.reference(who, Kind::Player)),
            GameRule::NoLegendRuleFor(what)
            | GameRule::AbilitiesAsThoughHaste(what)
            | GameRule::Clread13LoyaltyAnyTimeOf(what) => {
                self.at(tag, |w| w.selector(what));
            }
            GameRule::NextSpell { who, what, benefit } => {
                self.at(tag, |w| w.at("who", |w| w.reference(who, Kind::Player)));
                self.at(tag, |w| w.at("what", |w| w.selector(what)));
                self.r109_next_spell_benefit(benefit);
            }
            GameRule::SpellCost {
                applies_to, mana, ..
            } => self.at(tag, |w| {
                w.at("applies_to", |w| w.selector(applies_to));
                if applies_to.0.first() != Some(&crate::refs::Pred::Spell) {
                    w.problem("a spell cost rule selects spells: `Spell` comes first");
                }
                if mana.has_x() || mana.rest().symbols().is_empty() {
                    w.problem("a spell cost rule changes the cost by fixed mana");
                }
            }),
            GameRule::MayCastRather { only, .. } => {
                self.at(tag, |w| w.reference(only, Kind::Object));
            }
            GameRule::SpendManaAs {
                who,
                spells: Some(spells),
                abilities: Some(abilities),
                ..
            } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("spells", |w| w.selector(spells));
                w.at("abilities", |w| w.selector(abilities));
            }),
            GameRule::SpendManaAs {
                who,
                spells: None,
                abilities: Some(abilities),
                given,
                ..
            } => self.at(tag, |w| {
                w.spends_on_abilities(*given);
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("abilities", |w| w.selector(abilities));
            }),
            GameRule::SpendManaAs {
                who,
                spells: Some(spells),
                ..
            }
            | GameRule::PayLifeForOneSymbol { who, spells, .. } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("spells", |w| w.selector(spells));
            }),
            GameRule::ManaProduced { what, who, change } => self.at(tag, |w| {
                w.at("what", |w| w.selector(what));
                w.at("who", |w| w.reference(who, Kind::Player));
                if matches!(change, crate::modify::ManaChange::Times(0)) {
                    w.problem("a mana multiplier is at least one");
                }
            }),
            GameRule::MaxHandSize { who, size } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("size", |w| w.amount(size));
            }),
            GameRule::HandSizeChange { who, by } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("by", |w| w.amount(by));
            }),
            GameRule::UntapDuring { what, whose } => self.at(tag, |w| {
                w.at("what", |w| w.selector(what));
                w.at("whose", |w| w.reference(whose, Kind::Player));
            }),
            GameRule::R112UntapChosenType(who) | GameRule::Ce7DrawDuring(who) => {
                self.at(tag, |w| w.reference(who, Kind::Player));
            }
            GameRule::UntapLimit { who, what, .. } => self.at(tag, |w| {
                w.at("who", |w| w.reference(who, Kind::Player));
                w.at("what", |w| w.selector(what));
            }),
            _ => {}
        }
    }

    /// What a prohibition forbids: the selector of a source, or the event of a trigger (judged without a target or a
    /// triggering event).
    fn cant_action(&mut self, action: &Prohibited) {
        self.uses("Rule", &format!("Cant.{}", tag_of(action)));
        match action {
            Prohibited::ActivateKind { sources, .. }
            | Prohibited::Activate(sources)
            | Prohibited::PlayLands(sources)
            | Prohibited::BeCountered(sources)
            | Prohibited::BeTargeted(sources) => {
                self.at("action", |w| w.selector(sources));
            }
            Prohibited::Trigger(cause) => {
                let saved = std::mem::replace(&mut self.scope, Scope::new(&[], false));
                self.at("action", |w| w.trigger_pattern(cause));
                self.scope = saved;
            }
            Prohibited::Cast { filter, unless, .. } => {
                self.at("filter", |w| w.selector(filter));
                if let Some(unless) = unless {
                    self.at("unless", |w| w.condition(unless));
                }
            }
            Prohibited::Attack { unless } | Prohibited::R111AttackPlayer { unless } => {
                self.at("unless", |w| w.condition(unless));
            }
            Prohibited::R111CastOrPlay(cards) => {
                self.at("R111CastOrPlay", |w| w.selector(cards));
            }
            Prohibited::AttackPlaneswalkers(walkers) => {
                self.at("AttackPlaneswalkers", |w| w.selector(walkers));
            }
            Prohibited::PayCosts {
                life, sacrifice, ..
            } => {
                if let Some(sacrifice) = sacrifice {
                    self.at("sacrifice", |w| w.selector(sacrifice));
                } else if !life {
                    self.at("action", |w| {
                        w.problem("a ban on paying costs bans life or sacrifices");
                    });
                }
            }
            Prohibited::SkipStep(Step::Cleanup) => {
                self.at("action", |w| w.problem("the cleanup step can't be skipped"));
            }
            _ => {}
        }
    }

    /// The players a rule about losing, casting or combat damage names.
    fn w17b_rule(&mut self, tag: &str, rule: &GameRule) {
        if let GameRule::CantLoseGame {
            opponents_cant_win: true,
            life_only: true,
            ..
        } = rule
        {
            self.at(tag, |w| {
                w.problem(
                    "a rule that spares only the loss for life lets the opponents win as usual",
                );
            });
        }
        if let GameRule::CantLoseGame { who, .. }
        | GameRule::CantCastSpells { who, .. }
        | GameRule::ToughnessAssignsDamage(who)
        | GameRule::LethalByPower(who)
        | GameRule::DevotionIncreased { who, .. }
        | GameRule::DamageAsInfect(who)
        | GameRule::VentureLimit { who, .. } = rule
        {
            self.at(tag, |w| w.reference(who, Kind::Player));
        }
    }

    /// A static ability that changes a rule: the rule, the condition it works under and where its source must be.
    fn rule_ability(&mut self, rule: &GameRule, condition: Option<&Condition>, from: ZoneKind) {
        self.scope = Scope::new(&[], false);
        self.at("rule", |w| w.rule(rule));
        if let Some(condition) = condition {
            // A rule of a spell on the stack reads the X the spell announced ("If X is 5 or more, ...").
            let saved = std::mem::replace(&mut self.x_now, from == ZoneKind::Stack);
            self.at("condition", |w| w.condition(condition));
            self.x_now = saved;
        }
        self.rule_zone(rule, from);
    }

    /// A rule works from the battlefield, "this spell can't be countered" and "its damage can't be prevented" from the
    /// stack (CR 113.6b), and a card's
    /// permission to cast itself from its graveyard or from exile from there (CR 113.6), and its permission to cast itself
    /// from its owner's hand as though it had flash from the hand; a spell cost change also works from the command zone.
    fn rule_zone(&mut self, rule: &GameRule, from: ZoneKind) {
        let spell = matches!(rule, GameRule::CantBeCountered(Ref::This))
            || matches!(rule, GameRule::DamageCantBePrevented { source, combat: None } if source.0 == [Pred::This]);
        let c8_eg_itself = matches!(
            rule,
            GameRule::MayCast(permission)
                if permission.what.0 == [Pred::This] && permission.from == Some(from)
        );
        let ep27_flash = matches!(
            rule,
            GameRule::MayCast(permission)
                if permission.what.0 == [Pred::This] && permission.from.is_none() && permission.flash
        );
        match from {
            // The permission holds where the card is cast from, and nothing is cast from the battlefield.
            ZoneKind::Battlefield
                if matches!(rule, GameRule::MayCast(permission)
                    if permission.what.0 == [Pred::This] && permission.only.is_none()) =>
            {
                self.misbound.insert(
                    "MayCast: the permission to cast the card itself works on the battlefield only (`from`)"
                        .to_owned(),
                );
            }
            ZoneKind::Battlefield => {}
            ZoneKind::Stack if spell => {}
            ZoneKind::Graveyard | ZoneKind::Exile if c8_eg_itself => {}
            ZoneKind::Hand if ep27_flash => {}
            ZoneKind::Graveyard if matches!(rule, GameRule::CountsAsNamed(_)) => {}
            ZoneKind::Library if matches!(rule, GameRule::R7011CastWhileSearching) => {}
            _ if matches!(rule, GameRule::R7011CastWhileSearching) => self.at("from", |w| {
                w.problem("a card is cast while its owner searches from the library: write the rule with `from` Library");
            }),
            _ if matches!(rule, GameRule::CountsAsNamed(_)) => self.at("from", |w| {
                w.problem("a card counts as another name from a graveyard: write the rule with `from` Graveyard");
            }),
            // Eminence: "As long as ~ is in the command zone or on the battlefield, ...".
            ZoneKind::Command if matches!(rule, GameRule::SpellCost { .. }) => {}
            // "As long as ~ is on the stack, spells that target it cost {2} more to cast."
            ZoneKind::Stack
                if matches!(rule, GameRule::SpellCost { applies_to, .. }
                    if applies_to.0.contains(&Pred::Targeting(Selector::this()))) => {}
            _ if matches!(rule, GameRule::CanBeCommander) => self.at("from", |w| {
                w.problem("a card can be a commander in every zone: write the rule without `from`");
            }),
            _ if matches!(
                rule,
                GameRule::AnyNumberInDeck
                    | GameRule::UpToInDeck(_)
                    | GameRule::R116Rulebreaker(_)
                    | GameRule::Draft(_)
                    | GameRule::CantBeCopied
                    | GameRule::CantSpendMana
                    | GameRule::TaxAsLife(_)
                    | GameRule::SpendOnlyFrom(_)
                    | GameRule::R112SpendOnlyFromWay { .. }
            ) => self.at("from", |w| {
                w.problem("a deck rule holds outside the game: write the rule without `from`");
            }),
            _ => self.at("from", |w| {
                w.problem(
                    "a rule works from the battlefield, or from the stack when it says this spell can't be countered",
                );
            }),
        }
    }

    fn replace_when(&mut self, when: &ReplaceWhen) {
        self.uses("ReplaceWhen", &tag_of(when));
        if matches!(when, ReplaceWhen::Draw { except_draw_step, .. } if *except_draw_step > 0) {
            self.uses("ReplaceWhen", "Draw.ExceptDrawStep");
        }
        if matches!(when, ReplaceWhen::Draw { first: true, .. }) {
            self.uses("ReplaceWhen", "Draw.First");
        }
        match when {
            ReplaceWhen::R6001DamageBetweenChosen | ReplaceWhen::R117CreaturesSharingColor => {}
            ReplaceWhen::TokenCreation { controller, what } => {
                self.at("controller", |w| w.reference(controller, Kind::Player));
                if !what.is_empty() {
                    self.at("what", |w| w.w9c_token_kind(what));
                }
            }
            ReplaceWhen::Damage { to, source, .. } => {
                if let Some(to) = to {
                    self.at("to", |w| w.reference(to, Kind::Either));
                }
                self.at("source", |w| w.selector(source));
            }
            ReplaceWhen::R123DamageByTargeting { to } => {
                self.at("to", |w| w.reference(to, Kind::Either));
            }
            ReplaceWhen::ZoneChange { what, .. }
            | ReplaceWhen::Destroyed { what }
            | ReplaceWhen::Countered { what }
            | ReplaceWhen::R6503Resolves { what }
            | ReplaceWhen::TurnedFaceUp { what }
            | ReplaceWhen::Explores { what }
            | ReplaceWhen::Connives { what }
            | ReplaceWhen::P170bAssembles { what }
            | ReplaceWhen::Enters { what }
            | ReplaceWhen::R6105Uncycled { what }
            | ReplaceWhen::R115UntapStep { what }
            | ReplaceWhen::R6603Transforms { what }
            | ReplaceWhen::BecomesAttached { what } => {
                self.at("what", |w| w.selector(what));
            }
            ReplaceWhen::R614PutOnto { what, by } => self.r614_put_onto(what, by),
            ReplaceWhen::R115BeginStep { whose, .. } => {
                self.at("whose", |w| w.reference(whose, Kind::Player));
            }
            ReplaceWhen::R115CounteredBy { what, by } => {
                self.at("what", |w| w.selector(what));
                self.at("by", |w| w.reference(by, Kind::Player));
            }
            ReplaceWhen::Discarded { what, by, .. } => {
                self.at("what", |w| w.selector(what));
                if let Some(by) = by {
                    self.at("by", |w| w.reference(by, Kind::Player));
                }
            }
            ReplaceWhen::CountersPut {
                on,
                by,
                r113_keyword,
                ..
            } => {
                if let Some(keyword) = r113_keyword {
                    self.uses("CountersPut", "R113Keyword");
                    if !Keyword::NAMES.contains(&keyword.as_str())
                        && !crate::macros::is_keyword(&keyword.to_lowercase())
                    {
                        self.problem(format!("`{keyword}` is not a keyword"));
                    }
                }
                if let Some(by) = by {
                    self.at("by", |w| w.reference(by, Kind::Player));
                }
                if let Some(on) = on {
                    self.at("on", |w| w.reference(on, Kind::Either));
                }
            }
            ReplaceWhen::LifeGain { who, caused_own } => {
                if *caused_own {
                    self.uses("LifeGain", "CausedOwn");
                }
                self.at("who", |w| w.reference(who, Kind::Player));
            }
            ReplaceWhen::R1193LifeReducedTo { who, .. } => {
                self.at("who", |w| w.reference(who, Kind::Player));
            }
            ReplaceWhen::LifeLoss { who }
            | ReplaceWhen::R115LifePay { who }
            | ReplaceWhen::LoseGame { who }
            | ReplaceWhen::Mill { who }
            | ReplaceWhen::Proliferates { who }
            | ReplaceWhen::Scries { who }
            | ReplaceWhen::Surveils { who }
            | ReplaceWhen::CopiesSpell { who }
            | ReplaceWhen::Learns { who }
            | ReplaceWhen::R6700Draws { who }
            | ReplaceWhen::R111DrawBy { who, .. }
            | ReplaceWhen::Draw { who, .. }
            | ReplaceWhen::R6603DrawsSeveral { who, .. } => {
                self.at("who", |w| w.reference(who, Kind::Player));
            }
        }
    }

    /// A loss of the game is replaced only by steps that happen instead (every time, or the next time).
    fn ep27_lose_game(&mut self, when: &ReplaceWhen, by: &ReplaceBy) {
        if matches!(when, ReplaceWhen::LoseGame { .. })
            && !matches!(by, ReplaceBy::Instead(_) | ReplaceBy::InsteadNext(_))
        {
            self.problem("a loss of the game is replaced only by steps that happen instead");
        }
        if matches!(when, ReplaceWhen::LifeLoss { .. }) != matches!(by, ReplaceBy::LossTimes(_)) {
            self.problem("a loss of life is replaced only by a multiple of it, and only it is");
        }
        if matches!(when, ReplaceWhen::P170bAssembles { .. })
            && !matches!(by, ReplaceBy::Multiply(_))
        {
            self.problem("an assembly is replaced only by a multiple of it");
        }
        crate::r406_actions::r406_check(when, by, |problem| self.problem(problem));
        crate::r4708_actions::r4708_check(when, by, |problem| self.problem(problem));
        crate::r5516_learn::r5516_check(when, by, |problem| self.problem(problem));
        if matches!(when, ReplaceWhen::R6700Draws { .. }) != matches!(by, ReplaceBy::Add(_))
            && matches!(when, ReplaceWhen::R6700Draws { .. })
        {
            self.problem("a draw instruction is replaced only by drawing that many plus some more");
        }
        if matches!(when, ReplaceWhen::CopiesSpell { .. })
            && !matches!(by, ReplaceBy::AddAmount(Amount::Fixed(n)) if *n > 0)
        {
            self.problem(
                "a copy of a spell is replaced only by a fixed number of additional copies",
            );
        }
        if matches!(when, ReplaceWhen::BecomesAttached { .. })
            && !matches!(
                by,
                ReplaceBy::Choose(
                    EntersChoice::Color
                        | EntersChoice::CreatureType
                        | EntersChoice::R121CreatureNameAndType
                ) | ReplaceBy::R114ChooseObject(_)
            )
        {
            self.problem(
                "an attachment chooses only a color, a creature type, a creature card name with a creature type, or an object as it becomes attached",
            );
        }
        if matches!((when, by), (ReplaceWhen::Scries { .. }, ReplaceBy::Add(_))) {
            self.uses("Scries", "Add");
        }
    }

    /// What happens instead reads the event it replaces as a trigger reads its event: `Triggering` is the player or object
    /// the event is about, `Amount::Triggering` its amount and `Dealer` the source of damage. A step the engine cannot run
    /// in the middle of an event is named apart (`w5d_skipped`), so the rules are never offered as played.
    fn w5d_instead(&mut self, when: &ReplaceWhen, effects: &[Effect]) {
        if effects.is_empty() {
            self.problem("needs at least one effect");
        }
        for shape in w5d_skipped(effects) {
            // A draw a resolving ability causes and a countering are replaced in the middle of a resolution, which the cast joins
            // (CR 608.2g); any other event may happen with nothing resolving.
            let shape = match (shape, when) {
                (
                    "Instead.Casts",
                    ReplaceWhen::R111DrawBy { .. } | ReplaceWhen::R115CounteredBy { .. },
                ) => "Instead.R115CastsResolving",
                (shape, _) => shape,
            };
            self.uses("ReplaceBy", shape);
        }
        let saved = (self.scope.in_trigger, self.scope.dealer);
        self.scope.in_trigger = true;
        self.scope.dealer = matches!(
            when,
            ReplaceWhen::Damage { .. } | ReplaceWhen::R111DrawBy { .. }
        );
        let outer = self.event.take();
        self.effect_list("Instead", effects, false);
        self.event = outer;
        (self.scope.in_trigger, self.scope.dealer) = saved;
    }

    /// "Those tokens plus ...": tokens made with the ones of a token creation, by `CreateToken` steps alone.
    fn ep21_plus(&mut self, when: &ReplaceWhen, effects: &[Effect]) {
        if let ReplaceWhen::ZoneChange { .. } = when {
            return self.clw_as_it_leaves(when, effects);
        }
        if !matches!(when, ReplaceWhen::TokenCreation { .. }) {
            self.problem("only a token creation takes more tokens");
        }
        if !effects
            .iter()
            .all(|effect| matches!(effect, Effect::CreateToken { who: Ref::You, .. }))
        {
            self.problem("`Plus` makes tokens for the same player and nothing else");
        }
        self.w5d_instead(when, effects);
    }

    /// "If this leaves the battlefield, this effect continues until end of turn": the move happens, and its controller has
    /// the ability for the turn.
    fn clw_as_it_leaves(&mut self, when: &ReplaceWhen, effects: &[Effect]) {
        let own = matches!(when, ReplaceWhen::ZoneChange { what, from: Some(ZoneKind::Battlefield), .. }
            if what.0 == [Pred::This]);
        if !own {
            self.problem("only the source itself leaving the battlefield takes more with it");
        }
        if !matches!(effects, [Effect::R6051PlayerGains { who: Ref::You, .. }]) {
            self.problem("`Plus` beside a move gives its player abilities and nothing else");
        }
        self.w5d_instead(when, effects);
    }

    /// "Prevent that damage and ...": a prevention of damage whose steps read the event as `Instead` reads it.
    fn w9c_prevent_and(&mut self, when: &ReplaceWhen, effects: &[Effect]) {
        if !matches!(when, ReplaceWhen::Damage { .. }) {
            self.problem("only damage is prevented");
        }
        self.w5d_instead(when, effects);
    }

    /// The kind of token a token replacement covers is judged by the token's card: its types, subtypes, supertypes and
    /// colours, or their negation.
    fn w9c_token_kind(&mut self, what: &Selector) {
        self.selector(what);
        if !what.0.iter().all(w9c_token_pred) {
            self.problem("a kind of token is named by its types, subtypes, supertypes or colours");
        }
    }

    /// Damage redirected in part names an amount and a player or object to deal it to.
    fn r6f_redirect(&mut self, when: &ReplaceWhen, most: u32, to: &Ref) {
        if !matches!(when, ReplaceWhen::Damage { .. }) {
            self.problem("only damage is redirected in part");
        }
        if most == 0 {
            self.problem("redirecting no damage changes nothing");
        }
        self.at("to", |w| w.reference(to, Kind::Either));
    }

    /// The amount a shield counts as it begins, and the player or permanent a redirection of all the damage names; a
    /// counted prevention of anything but damage is a problem `replace_by` names.
    fn g11b_replace_by(&mut self, when: &ReplaceWhen, by: &ReplaceBy) {
        match by {
            ReplaceBy::PreventCounted(amount) if matches!(when, ReplaceWhen::Damage { .. }) => {
                // A shield over damage to targets gives each target its share of a division (`rmt2_shares`).
                if matches!(
                    when,
                    ReplaceWhen::Damage {
                        to: Some(Ref::Target(_)),
                        ..
                    }
                ) {
                    self.amounting = Amounting::Shared;
                }
                self.at("PreventCounted", |w| w.amount(amount));
            }
            ReplaceBy::PreventCountedAnd { most, effects }
                if matches!(when, ReplaceWhen::Damage { .. }) =>
            {
                self.at("most", |w| w.amount(most));
                // The effects run as each damage event is lessened, reading the targets fixed as the shield began.
                self.w9c_prevent_and(when, effects);
            }
            ReplaceBy::R121PreventCountedNext(amount)
                if matches!(when, ReplaceWhen::Damage { .. }) =>
            {
                self.at("R121PreventCountedNext", |w| w.amount(amount));
            }
            ReplaceBy::Redirect { to, optional, .. } => {
                if *optional {
                    self.uses("ReplaceBy", "Redirect.Optional");
                }
                self.r6f_redirect(when, 1, to);
            }
            ReplaceBy::Plus(effects) => self.ep21_plus(when, effects),
            _ => {}
        }
    }

    /// A permanent's replacement is not a shield, so it cannot prevent just the next damage.
    fn not_next_damage(&mut self, by: &ReplaceBy) {
        if matches!(
            by,
            ReplaceBy::PreventNext
                | ReplaceBy::MultiplyNext(_)
                | ReplaceBy::PreventNextAnd(_)
                | ReplaceBy::InsteadNext(_)
                | ReplaceBy::RedirectUpTo { .. }
                | ReplaceBy::RedirectCounted { .. }
                | ReplaceBy::Redirect { .. }
                | ReplaceBy::PreventCounted(_)
                | ReplaceBy::R121PreventCountedNext(_)
                | ReplaceBy::PreventCountedAnd { .. }
                | ReplaceBy::PreventHalfNext
                | ReplaceBy::PreventAllButNext(_)
        ) {
            self.problem("only a shield changes the next damage");
        }
    }

    /// Only the counters or the damage of an event are halved, and only damage is lessened or capped.
    fn ep24_half(&mut self, when: &ReplaceWhen, by: &ReplaceBy) {
        let damage = matches!(when, ReplaceWhen::Damage { .. });
        if *by == ReplaceBy::Half && !damage && !matches!(when, ReplaceWhen::CountersPut { .. }) {
            self.problem("only the counters or the damage of an event are halved");
        }
        match by {
            ReplaceBy::Subtract(_)
                if !damage && !matches!(when, ReplaceWhen::CountersPut { .. }) =>
            {
                self.problem("only damage or counters are lessened");
            }
            ReplaceBy::Cap(_) if !damage => self.problem("only damage is lessened or capped"),
            ReplaceBy::Subtract(0) => self.problem("subtracting nothing changes nothing"),
            ReplaceBy::Cap(0) => self.problem("capping damage at 0 is `Prevent`"),
            _ => {}
        }
    }

    /// The engine changes only the count of a mill (`ReplaceWhen.Mill.Other`) and halves only counters.
    fn e19_mill(&mut self, when: &ReplaceWhen, by: &ReplaceBy) {
        self.ep24_half(when, by);
        self.ep27_lose_game(when, by);
        if matches!(when, ReplaceWhen::Mill { .. })
            && !matches!(by, ReplaceBy::Multiply(_) | ReplaceBy::Add(_))
        {
            self.uses("ReplaceWhen", "Mill.Other");
        }
    }

    /// A dredge replaces a draw of at least one card; a move elsewhere or into the library replaces a move.
    fn g12a_moves(&mut self, when: &ReplaceWhen, by: &ReplaceBy) {
        match by {
            ReplaceBy::Dredge(cards) => {
                if !matches!(when, ReplaceWhen::Draw { .. }) {
                    self.problem("`Dredge` replaces a `Draw`");
                }
                if *cards == 0 {
                    self.problem("dredging no cards is drawing");
                }
            }
            ReplaceBy::IntoLibrary { place, .. }
                if !matches!(
                    when,
                    ReplaceWhen::ZoneChange { .. }
                        | ReplaceWhen::Countered { .. }
                        | ReplaceWhen::Discarded { .. }
                ) || matches!(place, crate::effect::Place::Below(_)) =>
            {
                self.problem(
                    "`IntoLibrary` replaces a `ZoneChange`, a `Countered` or a `Discarded`, on top, bottom or shuffled",
                );
            }
            ReplaceBy::MoveTo(_)
                if !matches!(
                    when,
                    ReplaceWhen::ZoneChange { .. }
                        | ReplaceWhen::Discarded { .. }
                        | ReplaceWhen::R6105Uncycled { .. }
                        | ReplaceWhen::Countered { .. }
                        | ReplaceWhen::R6503Resolves { .. }
                ) =>
            {
                self.problem("`MoveTo` replaces a `ZoneChange` or a `Discarded`");
            }
            ReplaceBy::BattlefieldUnderYours if !matches!(when, ReplaceWhen::Countered { .. }) => {
                self.problem("`BattlefieldUnderYours` replaces a `Countered`");
            }
            _ => {}
        }
    }

    /// A morph, megamorph or disguise cost: turning face up pays its parts as a special action
    /// (`Keyword.TurnUp.Cost.Discard`).
    /// A card revealed from the opening hand: the pattern and effects of the delayed trigger it sets up, as those of a
    /// triggered ability.
    fn opening_reveal(
        &mut self,
        when: &TriggerPattern,
        effects: &[Effect],
        only_if: Option<&Condition>,
    ) {
        self.at("when", |w| w.trigger_pattern(when));
        let saved = std::mem::replace(&mut self.scope.in_trigger, true);
        let outer = self.event.replace(binds(when));
        if let Some(condition) = only_if {
            self.at("only_if", |w| w.condition(condition));
        }
        self.effect_list("effects", effects, false);
        self.event = outer;
        self.scope.in_trigger = saved;
    }

    fn turn_up_cost(&mut self, cost: &Cost) {
        // "Morph {X}{B}{B}": X is announced as the permanent is turned face up.
        if cost.has_x() {
            self.uses("Keyword", "TurnUp.X");
        }
        self.at("cost", |w| w.cost(cost));
        self.parts_that_need_an_announcement("Keyword", "TurnUp.Cost", cost);
    }

    /// "Pay this as it would enter, or it goes to the graveyard": one sacrifice or one discard as an `Enters` happens, and
    /// a discard the player may decline, so the pace of a hidden hand shows nothing.
    fn pay_or_graveyard(&mut self, enters: bool, cost: &Cost, optional: bool) {
        if !enters {
            self.problem("only an `Enters` event is paid for or put into a graveyard");
        }
        let fixed = |count: &Amount| matches!(count, Amount::Fixed(1..));
        let one_pick = match &cost.0[..] {
            [CostItem::Sacrifice { count, .. }] => fixed(count),
            [CostItem::Discard { count, .. }] => fixed(count) && optional,
            // "As this creature enters, exile X creature cards from your graveyard. If you can't, ...": X is the X the
            // spell was cast with.
            [
                CostItem::ExileFromGraveyard {
                    count: Amount::X,
                    any_player: false,
                    ..
                },
            ] if !optional => {
                self.uses("ReplaceBy", "R118PayOrGraveyard.ExileX");
                true
            }
            _ => false,
        };
        if !one_pick {
            self.problem(
                "an entering is paid for with one sacrifice, one optional discard or an exile of X cards from the graveyard",
            );
        }
        let saved = std::mem::replace(&mut self.x_now, true);
        self.at("cost", |w| w.cost(cost));
        self.x_now = saved;
    }

    /// A counter for each card an entering paid with, of a kind chosen among two or more.
    fn r118_counter_each(&mut self, cost: &Cost, kinds: &[CounterKind]) {
        if kinds.is_empty() {
            return;
        }
        self.uses("ReplaceBy", "R118PayOrGraveyard.CounterEach");
        if kinds.len() < 2 {
            self.problem("a counter for each card paid is chosen among two kinds or more");
        }
        if !matches!(&cost.0[..], [CostItem::ExileFromGraveyard { .. }]) {
            self.problem("a counter for each card paid follows an exile of cards");
        }
    }

    /// A choice of words as a permanent enters offers two or more words.
    fn e15f_choose_word(&mut self, words: &[String]) {
        if words.len() < 2 || words.iter().any(String::is_empty) {
            self.problem("a choice of words offers two or more words");
        }
    }

    /// A choice of forms as a permanent enters: two or more, each made of changes a copy effect can make.
    fn r303_becomes_choice(&mut self, enters: bool, forms: &[Vec<Modification>]) {
        if !enters {
            self.problem("only an `Enters` or a `TurnedFaceUp` event becomes a chosen form");
        }
        if forms.is_empty() || forms.iter().any(Vec::is_empty) {
            self.problem("a choice of forms offers one form or more, each with a change");
        }
        let mut values = crate::definition::CardDefinition::new("form");
        if forms.iter().flatten().any(|change| !values.except(change)) {
            self.problem("a form changes only what a copy effect changes: types, subtypes, keywords, a fixed power and toughness");
        }
    }

    #[allow(clippy::too_many_lines)]
    fn replace_by(&mut self, when: &ReplaceWhen, by: &ReplaceBy) {
        self.uses("ReplaceBy", &tag_of(by));
        if matches!(by, ReplaceBy::IntoLibrary { optional: true, .. }) {
            self.uses("ReplaceBy", "IntoLibrary.Optional");
        }
        if matches!(by, ReplaceBy::UnderYourControl)
            && !matches!(
                when,
                ReplaceWhen::Enters { .. }
                    | ReplaceWhen::TokenCreation {
                        controller: Ref::Opponents,
                        ..
                    }
            )
        {
            self.problem("only a permanent entering or tokens an opponent would get come under your control instead");
        }
        if let ReplaceBy::Choose(kind) = by
            && let Some(shape) = crate::r4702_names::r4702_choice_shape(*kind)
        {
            self.uses("ReplaceBy", shape);
        }
        self.g11b_replace_by(when, by);
        self.g12a_moves(when, by);
        self.e19_mill(when, by);
        if let ReplaceWhen::TurnedFaceUp { what } = when
            && (*what != Selector::this()
                || !matches!(
                    by,
                    ReplaceBy::WithCounters { tapped: false, .. }
                        | ReplaceBy::R6702MayAttach(_)
                        | ReplaceBy::BecomesChoice(_)
                ))
        {
            self.problem(
                "turning face up only puts counters on the permanent itself, attaches it or gives it a chosen form",
            );
        }
        if matches!(when, ReplaceWhen::R6603DrawsSeveral { at_least, .. } if *at_least < 2)
            || matches!((when, by), (ReplaceWhen::R6603DrawsSeveral { .. }, by) if !matches!(by, ReplaceBy::Instead(_)))
        {
            self.problem("a draw of several cards is replaced only by steps instead, and only from two cards on");
        }
        if matches!(when, ReplaceWhen::R6603Transforms { .. })
            && !matches!(
                by,
                ReplaceBy::AsEnters(_) | ReplaceBy::Choose(_) | ReplaceBy::R6603AttachToPlayer
            )
        {
            self.problem(
                "a permanent that transforms has only effects or a choice as it turns over",
            );
        }
        let enters = matches!(
            when,
            ReplaceWhen::Enters { .. }
                | ReplaceWhen::BecomesAttached { .. }
                | ReplaceWhen::R6603Transforms { .. }
        );
        let zone_move = matches!(
            when,
            ReplaceWhen::ZoneChange { .. }
                | ReplaceWhen::Destroyed { .. }
                | ReplaceWhen::Countered { .. }
                | ReplaceWhen::R6503Resolves { .. }
                | ReplaceWhen::Discarded { .. }
                | ReplaceWhen::R6105Uncycled { .. }
                | ReplaceWhen::Enters { .. }
        );
        match by {
            ReplaceBy::Multiply(0) => self.problem("multiplying by zero is `Prevent`"),
            ReplaceBy::Add(0) => self.problem("adding nothing changes nothing"),
            ReplaceBy::Multiply(_) | ReplaceBy::Add(_) | ReplaceBy::AddAmount(_) if zone_move => {
                self.problem("a zone change has no number to change");
            }
            ReplaceBy::R6100AtLeast(_) if !matches!(when, ReplaceWhen::Damage { .. }) => {
                self.problem("only damage is raised to an amount");
            }
            ReplaceBy::AddAmount(amount)
            | ReplaceBy::R6100AtLeast(amount)
            | ReplaceBy::PreventAmount(amount)
            | ReplaceBy::R615PreventOfEachSource(amount)
            | ReplaceBy::R110MayPreventAmount(amount)
            | ReplaceBy::MayAddAmount(amount) => {
                self.at("amount", |w| w.amount(amount));
            }
            ReplaceBy::PreventAtMost(0) => self.problem("preventing no damage changes nothing"),
            ReplaceBy::PreventUpTo(0) => self.problem("preventing nothing changes nothing"),
            ReplaceBy::Prevent if zone_move => {
                self.problem("a zone change or an entering is not prevented");
            }
            by if prevents_in_part(by) && !matches!(when, ReplaceWhen::Damage { .. }) => {
                self.problem("only damage is prevented in part or once");
            }
            ReplaceBy::PreventRemovingCounter(_) if !matches!(when, ReplaceWhen::Damage { .. }) => {
                self.problem("only damage is prevented with a counter removed");
            }
            ReplaceBy::Instead(effects) | ReplaceBy::InsteadNext(effects) => {
                self.w5d_instead(when, effects);
            }
            ReplaceBy::RedirectUpTo { most, to } => self.r6f_redirect(when, *most, to),
            ReplaceBy::RedirectCounted { most, to } => {
                self.r6f_redirect(when, u32::MAX, to);
                self.at("most", |w| w.amount(most));
            }
            ReplaceBy::PreventAnd(effects)
            | ReplaceBy::PreventedAnd(effects)
            | ReplaceBy::PreventNextAnd(effects) => {
                self.w9c_prevent_and(when, effects);
            }
            ReplaceBy::WithCounters { count, .. } => {
                if !enters && !matches!(when, ReplaceWhen::TurnedFaceUp { .. }) {
                    self.problem("`WithCounters` replaces an `Enters` or a `TurnedFaceUp`");
                }
                let held = self.scope.r5511_entering;
                self.scope.r5511_entering = enters;
                self.at("count", |w| w.amount(count));
                self.scope.r5511_entering = held;
            }
            ReplaceBy::WithCountersAnd {
                count,
                mods: given,
                also,
                ..
            } => {
                if !also.is_empty() {
                    self.uses("ReplaceBy", "WithCountersAnd.Also");
                }
                for (i, more) in also.iter().enumerate() {
                    self.at("also", |w| w.at(i.to_string(), |w| w.amount(&more.count)));
                }
                self.enters_with_changes(enters, count, given, !also.is_empty());
            }
            ReplaceBy::Tapped
            | ReplaceBy::Untapped
            | ReplaceBy::Choose(_)
            | ReplaceBy::PayLifeOrTapped(_)
            | ReplaceBy::TappedForCounters { .. }
            | ReplaceBy::RevealOrTapped(_)
            | ReplaceBy::R6007RevealOrControl { .. }
            | ReplaceBy::BeholdOrTapped(_)
            | ReplaceBy::R7071ExileTwoAsCopy { .. }
            | ReplaceBy::Tribute(_)
            | ReplaceBy::Amplify(_)
            | ReplaceBy::MayWithCounters { .. }
            | ReplaceBy::Riot
            | ReplaceBy::DayIfNeither
            | ReplaceBy::WithCounterOf(_)
            | ReplaceBy::WithCountersOf { .. }
            | ReplaceBy::EntersPrepared
            | ReplaceBy::R122TappedAndAttacking
            | ReplaceBy::ChooseWord(_)
            | ReplaceBy::OpponentChooses(_)
            | ReplaceBy::UnderChosenOpponent
                if !enters =>
            {
                self.problem("only an `Enters` event is entered tapped, chosen on or paid for");
            }
            ReplaceBy::ChooseWord(words) => self.e15f_choose_word(words),
            ReplaceBy::BecomesChoice(forms) => {
                if matches!(when, ReplaceWhen::TurnedFaceUp { .. }) {
                    self.uses("ReplaceBy", "BecomesChoice.TurnedUp");
                    self.r303_becomes_choice(true, forms);
                } else {
                    self.r303_becomes_choice(enters, forms);
                }
            }
            ReplaceBy::Mill(count) => {
                if !enters {
                    self.problem("only an `Enters` event mills as it happens");
                }
                self.at("count", |w| w.amount(count));
            }
            ReplaceBy::AsEnters(effects) => {
                if !enters {
                    self.problem("only an `Enters` event has effects as it enters");
                }
                if effects.is_empty() {
                    self.problem("needs at least one effect");
                }
                self.effect_list("AsEnters", effects, false);
            }
            ReplaceBy::R614EntersThen(effects) => {
                if !matches!(
                    when,
                    ReplaceWhen::Enters { .. } | ReplaceWhen::R614PutOnto { .. }
                ) {
                    self.problem("only a permanent that would enter enters then has effects");
                }
                if effects.is_empty() {
                    self.problem("needs at least one effect");
                }
                self.effect_list("R614EntersThen", effects, false);
            }
            ReplaceBy::ChooseAfter { first, choice } => {
                if !enters {
                    self.problem("only an `Enters` event has effects as it enters");
                }
                if first.is_empty() {
                    self.problem("needs at least one effect before the choice");
                }
                if matches!(choice, EntersChoice::Chapter) {
                    self.problem("a chapter is chosen alone");
                }
                self.effect_list("ChooseAfter", first, false);
            }
            ReplaceBy::AsEntersWith { effects, count, .. } => {
                if !enters {
                    self.problem("only an `Enters` event has effects as it enters");
                }
                self.effect_list("AsEntersWith", effects, false);
                self.at("count", |w| w.amount(count));
            }
            ReplaceBy::Devour { counters, of } => {
                if !enters {
                    self.problem("only an `Enters` event devours");
                }
                if *counters == 0 {
                    self.uses("Keyword", "Devour.X");
                }
                self.at("of", |w| w.selector(of));
            }
            ReplaceBy::R6702MayAttach(to) => {
                if !matches!(when, ReplaceWhen::TurnedFaceUp { .. }) {
                    self.problem("only an Aura turned face up is attached as it turns");
                }
                self.at("to", |w| w.selector(to));
            }
            ReplaceBy::R109EntersAttached(to) => {
                if !matches!(when, ReplaceWhen::Enters { what } if *what == Selector::this()) {
                    self.problem("only the Equipment itself enters attached");
                }
                self.at("to", |w| w.selector(to));
            }
            ReplaceBy::R114ChooseObject(what) => {
                if !matches!(
                    when,
                    ReplaceWhen::Enters { what } | ReplaceWhen::BecomesAttached { what }
                        if *what == Selector::this()
                ) {
                    self.problem(
                        "only the permanent itself chooses an object as it enters or becomes attached",
                    );
                }
                self.at("what", |w| w.selector(what));
            }
            ReplaceBy::R612MayExchangeTextBoxes(with) => {
                if !matches!(when, ReplaceWhen::Enters { what } if *what == Selector::this()) {
                    self.problem("only the permanent itself exchanges its text box as it enters");
                }
                self.at("with", |w| w.selector(with));
            }
            ReplaceBy::R6603AttachToPlayer => {
                if !matches!(when, ReplaceWhen::R6603Transforms { what } if *what == Selector::this())
                {
                    self.problem(
                        "only the permanent itself is attached to a player as it transforms",
                    );
                }
            }
            ReplaceBy::PayLifeOrTapped(0) => self.problem("paying no life is entering untapped"),
            ReplaceBy::TappedForCounters { count: 0, .. } => {
                self.problem("entering tapped for no counters is a plain choice");
            }
            ReplaceBy::RevealOrTapped(of)
            | ReplaceBy::BeholdOrTapped(of)
            | ReplaceBy::R7071ExileTwoAsCopy { of }
            | ReplaceBy::R6007RevealOrControl { of, .. } => {
                self.at("of", |w| w.selector(of));
            }
            ReplaceBy::PayOrGraveyard {
                cost,
                optional,
                r118_counter_each,
            } => {
                self.pay_or_graveyard(enters, cost, *optional);
                self.r118_counter_each(cost, r118_counter_each);
            }
            ReplaceBy::WithCounterOf(kinds) if kinds.len() < 2 => {
                self.problem("a choice of a counter offers two kinds or more");
            }
            ReplaceBy::WithCountersOf { kinds, count }
                if *count < 2 || kinds.len() <= *count as usize =>
            {
                self.problem("a choice of different counters offers more kinds than it takes, and takes two or more");
            }
            ReplaceBy::HealFirst if !matches!(when, ReplaceWhen::Damage { .. }) => {
                self.problem("`HealFirst` replaces a `Damage`");
            }
            ReplaceBy::UmbraArmor if !matches!(when, ReplaceWhen::Destroyed { .. }) => {
                self.problem("`UmbraArmor` replaces a `Destroyed`");
            }
            ReplaceBy::Regenerate if !matches!(when, ReplaceWhen::Destroyed { .. }) => {
                self.problem("`Regenerate` replaces a `Destroyed`");
            }
            ReplaceBy::AsCopy {
                of,
                except,
                counters,
                except_if,
                r707_when_you_do,
                r115_turned_up,
                r121_copied_counters,
                ..
            } => {
                if !enters {
                    self.problem("only an `Enters` event is entered as a copy");
                }
                if *r115_turned_up {
                    self.uses("Copy", "Duration.R115UntilFaceDown");
                }
                if *r121_copied_counters {
                    self.uses("Copy", "R121CopiedCounters");
                }
                if !r707_when_you_do.is_empty() {
                    self.uses("Copy", "WhenYouDo");
                    self.effect_list_with(
                        "r707_when_you_do",
                        r707_when_you_do,
                        true,
                        Some(("copied", Kind::Object)),
                    );
                }
                self.at("of", |w| w.selector(of));
                self.r6104_entering_copy_exceptions(except);
                for (index, entry) in counters.iter().enumerate() {
                    self.at(format!("counters[{index}]"), |w| {
                        w.amount(&entry.count);
                        w.selector(&entry.of);
                    });
                }
                for (index, entry) in except_if.iter().enumerate() {
                    self.at(format!("except_if[{index}]"), |w| {
                        w.uses("Copy", "ExceptIf");
                        w.selector(&entry.of);
                        w.r6104_entering_copy_exceptions(&entry.except);
                    });
                }
            }
            ReplaceBy::NextBatch(inner) => {
                if !enters || matches!(**inner, ReplaceBy::NextBatch(_)) {
                    self.problem("only an `Enters` shield is used up by its next batch, once");
                }
                self.at("0", |w| w.replace_by(when, inner));
            }
            _ => {}
        }
    }

    fn face(&mut self, index: usize, face: &Face) {
        self.face = index;
        self.w6c_cost_x = w6c_cost_x(face);
        self.r283_keyword_x = r283_keyword_x(face);
        self.spell_targets = face
            .abilities
            .iter()
            .find_map(|a| matches!(a, Ability::Spell { .. }).then(|| a.targets().to_vec()))
            .unwrap_or_default();
        for (i, ability) in face.abilities.iter().enumerate() {
            self.at(format!("abilities[{i}]"), |w| w.ability(ability));
        }
    }
}

/// Whether the trigger is on an action of the card itself whose cost may hold an `{X}`: "when you cycle this card",
/// "when this creature becomes monstrous", "when this creature is turned face up". It reads the X of that cost.
fn w6c_reads_cost_x(when: &TriggerPattern) -> bool {
    matches!(
        when,
        TriggerPattern::Cycled { what, .. }
        | TriggerPattern::BecomesMonstrous { what }
        | TriggerPattern::TurnedFaceUp { what }
            if what.0.contains(&Pred::This)
    )
}

/// Whether a counted cost counts the cards of the payer named as such ("unless its controller discards their hand": the
/// cards in the hand of the controller of the target), which reads the same whoever counts it.
fn r283_counts_payers_own(count: &Amount, who: &Ref) -> bool {
    matches!(count, Amount::Count(Selector(preds))
        if preds.contains(&Pred::OwnedBy(who.clone())) && !matches!(who, Ref::You))
}

/// The filter of a cost item that picks cards or permanents.
fn r301_pick_filter(item: &CostItem) -> Option<&Selector> {
    match item {
        CostItem::ExileFromHand { filter, .. }
        | CostItem::Sacrifice { filter, .. }
        | CostItem::ExileFromGraveyard { filter, .. }
        | CostItem::RevealFromHand { filter, .. }
        | CostItem::ReturnToHand { filter, .. } => Some(filter),
        CostItem::Discard { filter, .. } => filter.as_ref(),
        _ => None,
    }
}

/// Whether the face has a madness, foretell or freerunning cost with an `{X}` ("Madness {X}{B}{B}").
fn r283_keyword_x(face: &Face) -> bool {
    face.abilities.iter().any(|ability| {
        matches!(
            ability,
            Ability::Keyword(Keyword::Madness(cost) | Keyword::Foretell(cost) | Keyword::Freerunning(cost))
                if has_x_mana(cost)
        )
    })
}

/// Whether the face has an `{X}` in a cycling cost or in the cost of an activated ability that makes it monstrous.
fn w6c_cost_x(face: &Face) -> bool {
    face.abilities.iter().any(|ability| match ability {
        Ability::Keyword(
            Keyword::Cycling(cost)
            | Keyword::Typecycling { cost, .. }
            | Keyword::Morph(cost)
            | Keyword::Megamorph(cost)
            | Keyword::Disguise(cost),
        ) => has_x_mana(cost),
        Ability::Activated { cost, effects, .. } => {
            has_x_mana(cost)
                && effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Monstrosity { .. }))
        }
        _ => false,
    })
}

/// Whether the trigger is "when this enters": the one trigger of a permanent that reads the X its spell was cast with.
fn enters_itself(when: &TriggerPattern) -> bool {
    matches!(
        when,
        TriggerPattern::ZoneChange {
            what,
            to: Some(ZoneKind::Battlefield),
            ..
        } if what.0.contains(&Pred::This)
    )
}

/// Whether the trigger is on a spell being cast, also as the nth such spell of the turn: it reads the X of that spell.
fn casts_a_spell(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::SpellCast { .. } => true,
        TriggerPattern::Nth { event, .. } => matches!(**event, TriggerPattern::SpellCast { .. }),
        _ => false,
    }
}

/// Whether the trigger is on a spell other than the card itself being cast, whose X the card does not print.
fn casts_another_spell(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::SpellCast { what, .. } => !what.0.contains(&Pred::This),
        TriggerPattern::Nth { event, .. } => casts_another_spell(event),
        _ => false,
    }
}

/// Whether a change of size counts what is other than the source: "each legendary creature gets +1/+1 for each other
/// legendary creature" counts beside the creature that gets it.
fn rul6_counts_beside_the_source(change: &Modification) -> bool {
    let beside =
        |amount: &Amount| matches!(amount, Amount::Count(of) if of.0.contains(&Pred::Other));
    matches!(change, Modification::ModifyPT { power, toughness } if beside(power) || beside(toughness))
}

/// Whether a static ability affects spells being cast: its selector holds the spell predicate.
fn names_spells(affected: &Ref) -> bool {
    matches!(affected, Ref::Each(selector) if selector.0.contains(&Pred::Spell))
}

/// Whether a static ability names cards in a hand, a library, a graveyard or exile, which an alternative cost given to
/// them works from ("Artifact cards ... in your hand have warp {2}{R}").
fn r111_names_cards_elsewhere(affected: &Ref) -> bool {
    matches!(affected, Ref::Each(selector) if selector.0.iter().any(|pred| matches!(pred,
        Pred::In(ZoneKind::Hand | ZoneKind::Library | ZoneKind::Graveyard | ZoneKind::Exile))))
}

/// Whether a trigger on the source's own entry asks `CastFrom` of it in its "if": the source is no spell any more.
fn clread14_asks_spell_of_a_permanent(ability: &Ability) -> bool {
    fn asked(pred: &Pred) -> bool {
        match pred {
            Pred::CastFrom(_) => true,
            Pred::Not(inner) => asked(inner),
            Pred::AnyOf(any) => any.iter().any(asked),
            _ => false,
        }
    }
    fn reads(condition: &Condition) -> bool {
        match condition {
            Condition::Matches {
                subject: Ref::This,
                selector,
            } => selector.0.iter().any(asked),
            Condition::All(all) | Condition::Any(all) => all.iter().any(reads),
            Condition::Not(inner) => reads(inner),
            _ => false,
        }
    }
    matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::ZoneChange {
                what,
                to: Some(ZoneKind::Battlefield),
                ..
            },
            intervening_if: Some(condition),
            ..
        } if what.0.contains(&Pred::This) && reads(condition)
    )
}

/// Whether an activated ability without targets adds mana in either branch of a condition and no other way: a mana
/// ability (CR 605.1a) the engine would put on the stack.
fn clread14_hides_mana(ability: &Ability) -> bool {
    let adds = |steps: &[Effect]| {
        !steps.is_empty()
            && steps
                .iter()
                .all(|step| matches!(step, Effect::AddMana { .. }))
    };
    matches!(ability, Ability::Activated { targets, effects, .. } if targets.is_empty()
        && matches!(effects.as_slice(), [Effect::If { then, otherwise, .. }] if adds(then) && adds(otherwise)))
}

/// Whether a static ability gives keywords a player can have (hexproof, shroud, protection) to players, and nothing else.
fn gives_player_keywords(affected: &Ref, mods: &[Modification]) -> bool {
    matches!(
        affected,
        Ref::You | Ref::Opponents | Ref::EachPlayer | Ref::AttachedPlayer
    ) && !mods.is_empty()
        && mods.iter().all(Modification::is_player_keyword)
}

/// Whether a static ability gives keywords a player can have to players and to the objects a selector names together:
/// "You and permanents you control have protection from Salamanders."
fn r305c_players_and_objects(affected: &Ref, mods: &[Modification]) -> bool {
    let Ref::Union(parts) = affected else {
        return false;
    };
    let players = parts
        .iter()
        .filter(|part| matches!(part, Ref::You | Ref::Opponents | Ref::EachPlayer))
        .count();
    let objects = parts
        .iter()
        .filter(|part| matches!(part, Ref::Each(_)))
        .count();
    players > 0
        && objects > 0
        && players + objects == parts.len()
        && !mods.is_empty()
        && mods.iter().all(Modification::is_player_keyword)
}

/// Whether a cost has a part that picks objects the effects can name.
fn picks(cost: &Cost) -> bool {
    cost.0.iter().any(|item| match item {
        CostItem::OneOf(costs) => costs.iter().any(picks),
        other => matches!(
            other,
            CostItem::Sacrifice { .. }
                | CostItem::Discard { .. }
                | CostItem::ExileFromGraveyard { .. }
                | CostItem::ExileFromHand { .. }
                | CostItem::RevealFromHand { .. }
                | CostItem::AlikeFromHand { .. }
                | CostItem::ReturnToHand { .. }
                | CostItem::ExilePermanents { .. }
                | CostItem::ExileSpell { .. }
                | CostItem::TapPermanents { .. }
                | CostItem::Clread23TapAlike { .. }
                | CostItem::UntapPermanents { .. }
                | CostItem::TapPower { .. }
                | CostItem::CollectEvidence(_)
                | CostItem::R6702CollectEvidenceX
                | CostItem::R6702SacrificeUpTo { .. }
                | CostItem::R6702ExileTotalX { .. }
                | CostItem::ExileCardTypes(_)
                | CostItem::ExileTotalValue { .. }
                | CostItem::Blight(_)
                | CostItem::Behold { .. }
                | CostItem::R6012ChooseOrExiled { .. }
                | CostItem::Lc4UnattachFrom { .. }
                | CostItem::ExiledToGraveyard { .. }
                | CostItem::ToLibrary { .. }
                | CostItem::Craft { .. }
                | CostItem::Forage
                | CostItem::ExileTop(_)
                | CostItem::Mill(_)
                | CostItem::DiscardRandom(_)
        ),
    })
}

/// Whether a payment an effect asks announces an X: an `{X}` in its mana, or energy or life of that count.
/// Whether the keyword's cost is paid in place of the mana cost of the spell (CR 118.9), so its parts read the X announced.
const fn r379_replaces_cost(keyword: &Keyword) -> bool {
    matches!(
        keyword,
        Keyword::Flashback(_)
            | Keyword::Escape(_)
            | Keyword::Evoke(_)
            | Keyword::Dash(_)
            | Keyword::Blitz(_)
            | Keyword::Prowl(_)
            | Keyword::Spectacle(_)
            | Keyword::Disturb(_)
            | Keyword::Mayhem(_)
            | Keyword::Emerge(_)
            | Keyword::R6701EmergeFromArtifact(_)
            | Keyword::Harmonize(_)
            | Keyword::R116BeamMeUp(_)
            | Keyword::Freerunning(_)
            | Keyword::Bestow(_)
            | Keyword::MoreThanMeetsTheEye(_)
    )
}

fn announces_x(cost: &Cost) -> bool {
    has_x_mana(cost)
        || cost.0.iter().any(|item| {
            matches!(
                item,
                CostItem::PayEnergy(Amount::X)
                    | CostItem::PayLife(Amount::X)
                    | CostItem::R6702CollectEvidenceX
            ) || r4710_among_x(item)
                || r6602_discard_by_x(item)
                || cle_sacrifice_by_x(item)
        })
}

/// Whether the part sacrifices a permanent whose filter reads X ("Sacrifice an artifact with mana value X"): the X is
/// announced with the activation and the permanent must match it (CR 107.3a, 601.2b).
fn cle_sacrifice_by_x(item: &CostItem) -> bool {
    matches!(
        item,
        CostItem::Sacrifice {
            count: Amount::Fixed(1),
            filter,
            ..
        } if filter.r301_reads_x()
    )
}

/// Whether the part discards a card whose filter reads X ("Discard a card with mana value X"): the X is announced with
/// the activation and the discarded card must match it (CR 107.3, 601.2b).
fn r6602_discard_by_x(item: &CostItem) -> bool {
    matches!(
        item,
        CostItem::Discard {
            count: Amount::Fixed(1),
            filter: Some(filter),
        } if filter.r301_reads_x()
    )
}

/// Whether the part removes X counters from among permanents.
fn r4710_among_x(item: &CostItem) -> bool {
    matches!(
        item,
        CostItem::RemoveCountersAmong {
            count: Amount::X,
            ..
        }
    )
}

/// The tag of mana read from one player's game (`CommanderIdentity`, `ProducedBy`), through `Instead` on either side.
fn fix19_per_player(mana: &Produce) -> Option<&'static str> {
    match mana {
        Produce::CommanderIdentity(_) => Some("CommanderIdentity"),
        Produce::ProducedBy { .. } => Some("ProducedBy"),
        Produce::EachColorAmong(_) => Some("EachColorAmong"),
        Produce::AnyColorAmong(_) => Some("AnyColorAmong"),
        Produce::Devotion => Some("Devotion"),
        Produce::Instead { base, instead, .. } => {
            fix19_per_player(base).or_else(|| fix19_per_player(instead))
        }
        _ => None,
    }
}

/// Whether a cost has an `{X}` in its mana.
fn has_x_mana(cost: &Cost) -> bool {
    cost.0
        .iter()
        .any(|item| matches!(item, CostItem::Mana(mana) if mana.has_x()))
}

/// Every primitive an ability uses, named `Effect.DealDamage`, `Keyword.Flying`, `Trigger.ZoneChange`,
/// `Cost.Tap`, `Mod.ModifyPT`, `ReplaceWhen.TokenCreation`, `ReplaceBy.Multiply` or `Ability.Loyalty`;
/// an ability with a `limit`, a zone other than the battlefield or sorcery timing also uses `Ability.Limit`,
/// `Ability.From` or `Ability.Sorcery`.
/// A value the engine cannot read yet is named too, wherever it stands (a condition, an amount, a selector):
/// `Amount.Kicks` and `Condition.Kicked`, and a divided amount read anywhere but as the amount of damage or counters
/// (`Amount.Divided.Elsewhere`, `Amount.EvenShare.Elsewhere`). A loyalty ability whose cost is `-X` names `Cost.Loyalty.X`.
///
/// A plain `{T}: Add {X}` is one primitive, [`PLAIN_MANA_ABILITY`]: the engine runs that exact shape
/// and not the general ability, cost and effect it is made of.
pub fn used_primitives(ability: &Ability) -> BTreeSet<String> {
    if plain_mana_ability(ability).is_some() {
        return BTreeSet::from([PLAIN_MANA_ABILITY.to_owned()]);
    }
    let tokens = BTreeSet::new();
    let mut walker = Walker::new(&tokens);
    walker.ability(ability);
    walker.uses
}

/// Whether a change of an object by its own ability, under no condition, defines it (CR 604.3a): a subtype, colors or power
/// and toughness that no choice or note of the permanent on the battlefield gives.
fn fixes_itself(change: &Modification) -> bool {
    match change {
        Modification::SetColors(_)
        | Modification::AddColors(_)
        | Modification::SetCommanderColor
        | Modification::AddSubtype(_)
        | Modification::AddAllCreatureTypes => true,
        Modification::SetPT { power, toughness } => ![power, toughness]
            .iter()
            .any(|n| matches!(n, Amount::R113Stored { .. })),
        _ => false,
    }
}

/// The references of `ability` that its trigger's event does not bind as they are read: "that creature" of damage to a
/// player, "it" of an event that has no doer; and a change of its own types, subtypes, colors or power and toughness that
/// is not said to be characteristic-defining (CR 604.3). Rules with one play other than the card says, whatever they are
/// written back as.
pub fn misbound(ability: &Ability) -> BTreeSet<String> {
    let tokens = BTreeSet::new();
    let mut walker = Walker::new(&tokens);
    walker.ability(ability);
    walker.misbound
}

/// Whether a step that takes a player or an object names the player the event of `ability` is about, so its words must say
/// a player: "deals 2 damage to that player", never "to it".
pub(crate) fn names_player(ability: &Ability) -> bool {
    let tokens = BTreeSet::new();
    let mut walker = Walker::new(&tokens);
    walker.ability(ability);
    walker.names_player
}

fn check_fingerprint(walker: &mut Walker<'_>, face: &Face, status: ImplStatus) {
    let fingerprint = &face.oracle_fingerprint;
    let well_formed = fingerprint.len() == 32
        && fingerprint
            .chars()
            .all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    if fingerprint.is_empty() {
        if matches!(status, ImplStatus::Full | ImplStatus::Partial) {
            walker.problem("rules need the fingerprint of the oracle text they were written for");
        }
    } else if !well_formed {
        walker.problem("the fingerprint is 32 lowercase hex characters");
    }
}

fn check_status(walker: &mut Walker<'_>, card: &Card) {
    let manual = card.abilities().filter(|(_, a)| a.is_manual()).count();
    let modelled = card.abilities().count() - manual;
    let ok = match card.impl_status {
        ImplStatus::Full => manual == 0,
        ImplStatus::Partial => manual > 0 && modelled > 0,
        ImplStatus::Manual | ImplStatus::Unplayable => manual + modelled == 0,
    };
    if !ok {
        let status = tag_of(&card.impl_status);
        walker.at("impl_status", |w| {
            w.problem(match card.impl_status {
                ImplStatus::Full => format!("{status} cards have no clauses left to the table ({manual} found)"),
                ImplStatus::Partial => format!("Partial cards have at least one clause left to the table and one modelled ability ({manual} and {modelled} found)"),
                _ => format!("{status} cards have no abilities ({} found)", manual + modelled),
            });
        });
    }
}

fn check_spans(walker: &mut Walker<'_>, face: &Face) {
    let spans: Vec<_> = face
        .abilities
        .iter()
        .enumerate()
        .filter_map(|(i, a)| match a {
            Ability::Manual { span, .. } => Some((i, *span)),
            _ => None,
        })
        .collect();
    for (n, (i, span)) in spans.iter().enumerate() {
        if spans[..n].iter().any(|(_, earlier)| earlier.overlaps(span)) {
            walker.at(format!("abilities[{i}]"), |w| {
                w.at("Manual", |w| w.problem("overlaps an earlier clause"));
            });
        }
    }
}

/// Walks a whole card, collecting its problems, the uses of X and the card names it mentions.
fn walk<'a>(card: &Card, tokens: &'a BTreeSet<String>) -> Walker<'a> {
    let mut walker = Walker::new(tokens);
    walker.w7e_has_devour = card
        .abilities()
        .any(|(_, a)| matches!(a, Ability::Keyword(Keyword::Devour { .. })));
    walker.has_kicker = card
        .abilities()
        .any(|(_, a)| matches!(a, Ability::Keyword(k) if k.is_kicker()));
    walker.czh_has_alternative = card.abilities().any(|(_, a)| {
        matches!(
            a,
            Ability::AltCast {
                way: CastWay::Alternative,
                ..
            }
        )
    });
    walker.kickers = card
        .abilities()
        .filter_map(|(_, a)| match a {
            Ability::Keyword(Keyword::Kicker(cost)) => Some(cost.clone()),
            _ => None,
        })
        .collect();
    walker.has_additional_cost = card.abilities().any(|(_, a)| match a {
        Ability::AdditionalCost { required, .. } => !required,
        // A macro keyword that expands into an optional cost (teamwork) gives one, as the engine announces it.
        Ability::Keyword(Keyword::Macro { name, amount }) => {
            crate::macros::keyword_abilities(name, *amount).is_some_and(|abilities| {
                abilities.iter().any(|ability| {
                    matches!(
                        ability,
                        Ability::AdditionalCost {
                            required: false,
                            ..
                        }
                    )
                })
            })
        }
        Ability::Keyword(keyword) => keyword.has_additional_cost(),
        _ => false,
    });
    walker.counts_x = card.abilities().any(|(_, a)| {
        matches!(a, Ability::AdditionalCost { cost, required: true, .. } if cost.has_x()
            // "choose a number between 0 and 5": the number is announced as the X.
            || cost.0.iter().any(|item| matches!(item, CostItem::R110ChooseNumber { .. })))
    });
    // An optional cost names what it took once paid ("If you revealed a Dragon card or chose a Dragon ...").
    walker.pays_objects = card.abilities().any(|(_, a)| {
        matches!(a, Ability::AdditionalCost { cost, .. } if picks(cost))
                // A way to cast the card for a cost that takes objects ("the returned creature").
                || matches!(a, Ability::AltCast { cost: Some(cost), .. } if picks(cost))
                // A kicker that discards names the discarded card ("the discarded card's mana value").
                || matches!(a, Ability::Keyword(crate::keyword::Keyword::Kicker(cost)) if picks(cost))
                // Emerge sacrifices a creature ("the sacrificed creature's toughness").
                || matches!(
                    a,
                    Ability::Keyword(
                        crate::keyword::Keyword::Emerge(_)
                            | crate::keyword::Keyword::R6701EmergeFromArtifact(_)
                    )
                )
    });
    if !is_uuid(&card.oracle_id) {
        walker.at("oracle_id", |w| w.problem("not a lowercase UUID"));
    }
    if card.faces.is_empty() || card.faces.len() > 4 {
        walker.at("faces", |w| w.problem("a card has one to four faces"));
    }
    let joined = card
        .faces
        .iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>()
        .join(" // ");
    if card.name.is_empty() || card.name != joined {
        walker.at("name", |w| {
            w.problem(format!(
                "the name is the face names joined by \" // \": expected `{joined}`"
            ));
        });
    }
    let mut seen = BTreeSet::new();
    for (index, face) in card.faces.iter().enumerate() {
        walker.at(format!("faces[{index}]"), |w| {
            if face.name.is_empty() || !seen.insert(face.name.clone()) {
                w.at("name", |w| w.problem("face names are non-empty and unique"));
            }
            check_fingerprint(w, face, card.impl_status);
            check_spans(w, face);
            w.face(index, face);
        });
    }
    check_status(&mut walker, card);
    walker
}

/// The problems of a card file by itself, with `tokens` the ids of the predefined tokens.
pub(crate) fn check_card(card: &Card, tokens: &BTreeSet<String>) -> Vec<Problem> {
    walk(card, tokens).problems
}

/// The problems of a dungeon room's ability, with `tokens` the ids of the predefined tokens.
pub(crate) fn w11d_check_room(ability: &Ability, tokens: &BTreeSet<String>) -> Vec<Problem> {
    let mut walker = Walker::new(tokens);
    walker.ability(ability);
    walker.problems
}

/// The problems of a predefined token by itself.
pub(crate) fn check_token(id: &str, spec: &TokenSpec, tokens: &BTreeSet<String>) -> Vec<Problem> {
    let mut walker = Walker::new(tokens);
    if !is_name(id) {
        walker.at("id", |w| {
            w.problem("a token id is lowercase letters, digits and underscores");
        });
    }
    walker.at("token", |w| w.token_spec(spec, false));
    walker.problems
}

fn type_words(type_line: &str) -> (Vec<&str>, Vec<&str>) {
    let (types, subtypes) = type_line.split_once('\u{2014}').unwrap_or((type_line, ""));
    (
        types.split_whitespace().collect(),
        subtypes.split_whitespace().collect(),
    )
}

/// Whether an instant or sorcery does something as it is cast with no `Spell` ability: a keyword line of cascade alone
/// (Into the Time Vortex, Throes of Chaos) cascades and then resolves with nothing to do.
pub(crate) fn w17a_casting_does_something(abilities: &[Ability]) -> bool {
    abilities
        .iter()
        .any(|ability| matches!(ability, Ability::Keyword(Keyword::Cascade)))
}

/// The names of the cards the rules of `card` name (a search for a card by name, a partner with), as written.
pub fn named_cards(card: &Card) -> BTreeSet<String> {
    let tokens = BTreeSet::new();
    walk(card, &tokens)
        .names
        .into_iter()
        .map(|(_, _, name)| name)
        .collect()
}

/// Names printed only on tokens another card makes, lowercase, which a card may name ("a creature you control named
/// Vecna", the token of Book of Vile Darkness).
const R6018_TOKEN_NAMES: [&str; 1] = ["vecna"];

/// The problems of a card file against the imported card: names, fingerprints, keywords and the
/// printed characteristics its abilities rely on.
pub(crate) fn check_printed(
    card: &Card,
    printed: &PrintedCard,
    known_names: &BTreeSet<String>,
    tokens: &BTreeSet<String>,
) -> Vec<Problem> {
    let checked = walk(card, tokens);
    let (x_uses, names, granted) = (checked.x_uses, checked.names, checked.granted);
    let own_tokens = checked.rmt7_token_names;
    let mut walker = Walker::new(tokens);
    if card.oracle_id != printed.oracle_id {
        walker.at("oracle_id", |w| {
            w.problem(format!(
                "the imported card has oracle id {}",
                printed.oracle_id
            ));
        });
    }
    if card.name != printed.name {
        walker.at("name", |w| {
            w.problem(format!("the imported name is `{}`", printed.name));
        });
    }
    if card.faces.len() != printed.faces.len() {
        walker.at("faces", |w| {
            w.problem(format!(
                "the imported card has {} face(s), the file {}",
                printed.faces.len(),
                card.faces.len()
            ));
        });
        return walker.problems;
    }
    let live = matches!(card.impl_status, ImplStatus::Full | ImplStatus::Partial);
    for (index, (face, shown)) in card.faces.iter().zip(&printed.faces).enumerate() {
        walker.at(format!("faces[{index}]"), |w| {
            check_face_printed(w, card.impl_status, face, shown, live);
        });
    }
    if live {
        for keyword in &printed.keywords {
            if Keyword::is_known_name(keyword) && !has_keyword(card, printed, keyword, &granted) {
                walker.at("faces", |w| {
                    w.problem(format!(
                        "the imported card has the keyword `{keyword}` but no face has it"
                    ));
                });
            }
        }
    }
    for (face, path) in x_uses {
        // "Kicker {X}": a kicked spell announces X, which its permanent's enters trigger reads (CR 107.3m).
        let kicker_x = card.faces.get(face).is_some_and(|face| {
            face.abilities.iter().any(|ability| {
                matches!(ability, Ability::Keyword(Keyword::Kicker(cost)) if cost.has_x())
            })
        });
        // "As an additional cost to cast this spell, waterbend {X}": the caster announces X for that cost (CR 601.2b).
        let additional_x = card.faces.get(face).is_some_and(|face| {
            face.abilities.iter().any(|ability| {
                matches!(ability, Ability::AdditionalCost { cost, required: true, .. } if cost.has_x())
                    || r116_picks_by_x(ability)
                    || r118_required_picks_by_x(ability)
            })
        });
        if !printed.faces[face].mana_cost.contains("{X}") && !kicker_x && !additional_x {
            walker.path = vec![path];
            walker.problem("uses X but the imported mana cost has none");
        }
    }
    for (_, path, name) in names {
        let lower = name.to_lowercase();
        if !known_names.contains(&lower)
            && !own_tokens.contains(&lower)
            && !R6018_TOKEN_NAMES.contains(&lower.as_str())
        {
            walker.path = vec![path];
            walker.problem(format!("no imported card is named `{name}`"));
        }
    }
    walker.problems
}

/// Whether some face has the keyword as an ability, an ability grants it (`granted`: the
/// `AddKeyword`s and the keyword abilities of tokens and of granted abilities, which Scryfall lists
/// for "Enchanted creature has flying" and "a token with flying" as for a keyword line), or a
/// `Manual` clause names it in that face's printed text (a typecycling or landwalk form).
/// Whether the ability is an optional sacrifice of one permanent by the X the caster announces with it ("you may
/// sacrifice a creature with power X", casualty X).
fn r116_picks_by_x(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::AdditionalCost {
            required: false,
            ..
        }
    ) && sacrifices_one_by_x(ability)
}

/// Whether the ability is a required sacrifice of one permanent by the X the caster announces with the cast ("sacrifice an
/// artifact or creature with mana value X", CR 601.2b).
fn r118_required_picks_by_x(ability: &Ability) -> bool {
    matches!(ability, Ability::AdditionalCost { required: true, .. })
        && sacrifices_one_by_x(ability)
}

/// Whether the ability is an additional cost of sacrifices of one permanent each, by a filter that reads X.
fn sacrifices_one_by_x(ability: &Ability) -> bool {
    matches!(ability, Ability::AdditionalCost { cost, .. }
        if !cost.0.is_empty()
            && cost.0.iter().all(|item| matches!(item, CostItem::Sacrifice { filter, count }
                if *count == Amount::one() && filter.r301_reads_x())))
}

fn has_keyword(card: &Card, printed: &PrintedCard, keyword: &str, granted: &[Keyword]) -> bool {
    granted.iter().any(|k| lists(k, keyword))
        // Equip with an option is the attach abilities, which the equip line of the text stands for.
        || (keyword.eq_ignore_ascii_case("Equip")
            && card.faces.iter().any(|face| {
                (0..face.abilities.len())
                    .any(|at| crate::compile::equip_line(&face.abilities[at..]).is_some())
            }))
        // Casualty X is its optional sacrifice by X and its copy trigger (`r116_picks_by_x`).
        || (keyword.eq_ignore_ascii_case("Casualty")
            && card.abilities().any(|(_, ability)| r116_picks_by_x(ability)))
        || card.abilities().any(|(face, ability)| match ability {
            Ability::Keyword(k) => lists(k, keyword),
            // A sticker sheet lists the keywords of its ability stickers.
            Ability::Sticker(crate::ability::Sticker::Ability { ability, .. })
                if crate::compile::sticker_keywords(ability)
                    .into_iter()
                    .any(|k| lists(k, keyword)) =>
            {
                true
            }
            ability if mentions_keyword(ability, keyword) => true,
            Ability::Manual { span, .. } => printed
                .faces
                .get(face)
                .and_then(|shown| span.slice(&shown.oracle_text))
                .is_some_and(|clause| {
                    names_keyword(clause, keyword)
                        || (keyword.eq_ignore_ascii_case("Typecycling")
                            && names_typecycling(clause))
                        || (keyword.eq_ignore_ascii_case("Landwalk") && names_landwalk(clause))
                        // Scryfall lists `Plot` for a card that makes another one plotted (CR 702.170).
                        || (keyword.eq_ignore_ascii_case("Plot") && names_keyword(clause, "plotted"))
                }),
            _ => false,
        })
}

/// Whether the ability names the keyword as a word of its own rules: an exert cost, a search for a creature with reach.
/// Scryfall lists those keywords for such a card as for a keyword line.
fn mentions_keyword(ability: &Ability, keyword: &str) -> bool {
    fn names(value: &serde_json::Value, keyword: &str) -> bool {
        match value {
            serde_json::Value::String(word) => word.eq_ignore_ascii_case(keyword),
            serde_json::Value::Array(items) => items.iter().any(|item| names(item, keyword)),
            // Taking a keyword away names it and grants nothing.
            serde_json::Value::Object(map) => map.iter().any(|(key, item)| {
                key.eq_ignore_ascii_case(keyword)
                    || (key != "RemoveKeyword" && names(item, keyword))
            }),
            _ => false,
        }
    }
    serde_json::to_value(ability).is_ok_and(|value| names(&value, keyword))
}

/// Whether Scryfall lists `keyword` (any case) for a card that has the keyword `k`.
fn lists(k: &Keyword, keyword: &str) -> bool {
    k.name().eq_ignore_ascii_case(keyword)
        // "Modular—Sunburst": sunburst sets the number of the other keyword (CR 702.44c).
        || (keyword.eq_ignore_ascii_case("Sunburst")
            && matches!(k, Keyword::MacroX { x: Amount::ColorsSpent, .. }))
        // Scryfall lists `Partner` as well for a "Partner with" card and a "Partner—text" card (CR 702.124).
        || (matches!(k, Keyword::PartnerWith(_) | Keyword::PartnerGroup(_))
            && Keyword::Partner.name().eq_ignore_ascii_case(keyword))
        // Scryfall lists `Enchant` for an Aura that enchants a player as it does for any other.
        || (matches!(k, Keyword::EnchantPlayer { .. }) && "Enchant".eq_ignore_ascii_case(keyword))
        // Scryfall lists `Emerge` for emerge from artifact.
        || (matches!(k, Keyword::R6701EmergeFromArtifact(_)) && "Emerge".eq_ignore_ascii_case(keyword))
        // Scryfall lists `Crew` for a crew that may be activated only once each turn.
        || (matches!(k, Keyword::CrewOnce(_)) && "Crew".eq_ignore_ascii_case(keyword))
        // Scryfall lists `Equip` for an Equipment that equips only some creatures as for any other.
        || (matches!(k, Keyword::EquipTo { .. })
            && Keyword::Equip(Cost::default()).name().eq_ignore_ascii_case(keyword))
        // Scryfall lists `Cumulative upkeep` for a cumulative upkeep whose cost is an action.
        || (matches!(k, Keyword::CumulativeUpkeepActs { .. })
            && "Cumulative upkeep".eq_ignore_ascii_case(keyword))
        // Scryfall lists `Hexproof` for "hexproof from black" as for plain hexproof.
        || (matches!(k, Keyword::HexproofFrom(_)) && "Hexproof".eq_ignore_ascii_case(keyword))
        // Scryfall lists `Cycling` as well for a typecycling card (CR 702.29).
        || (matches!(k, Keyword::Typecycling { .. })
            && Keyword::Cycling(Cost::default()).name().eq_ignore_ascii_case(keyword))
        // Scryfall lists `Trample` as well for trample over planeswalkers, a variant of trample (CR 702.19c).
        || (matches!(k, Keyword::TrampleOverPlaneswalkers) && "Trample".eq_ignore_ascii_case(keyword))
}

/// Whether the clause holds the keyword (any case) at the end of a word: no letter or digit
/// follows it inside the clause. No word has to start there, so `Plainscycling` names `Cycling`
/// but `Flashback` does not name `Flash`.
fn names_keyword(clause: &str, keyword: &str) -> bool {
    let (clause, keyword) = (clause.to_ascii_lowercase(), keyword.to_ascii_lowercase());
    clause.match_indices(&keyword).any(|(at, found)| {
        let after = clause
            .get(at + found.len()..)
            .and_then(|rest| rest.chars().next());
        !after.is_some_and(char::is_alphanumeric)
    })
}

/// Whether the clause has a word that is a typecycling: some letters before `cycling` (`Plainscycling`).
fn names_typecycling(clause: &str) -> bool {
    clause.split(|c: char| !c.is_alphabetic()).any(|word| {
        let word = word.to_ascii_lowercase();
        word.len() > "cycling".len() && word.ends_with("cycling")
    })
}

/// Whether the clause has a word that is a landwalk: some letters before `walk` (`Mountainwalk`), which
/// Scryfall lists as `Landwalk` (CR 702.14).
fn names_landwalk(clause: &str) -> bool {
    clause.split(|c: char| !c.is_alphabetic()).any(|word| {
        let word = word.to_ascii_lowercase();
        word.len() > "walk".len() && word.ends_with("walk")
    })
}

fn check_face_printed(
    walker: &mut Walker<'_>,
    status: ImplStatus,
    face: &Face,
    shown: &PrintedFace,
    live: bool,
) {
    if face.name != shown.name {
        walker.at("name", |w| {
            w.problem(format!("the imported face is named `{}`", shown.name));
        });
    }
    let now = oracle_fingerprint(&shown.oracle_text);
    if live && face.oracle_fingerprint != now {
        walker.at("oracle_fingerprint", |w| {
            w.problem(format!(
                "the oracle text changed since the rules were written (file {}, imported {now})",
                face.oracle_fingerprint
            ));
        });
    }
    let (types, subtypes) = type_words(&shown.type_line);
    let is_spell = types.iter().any(|t| matches!(*t, "Instant" | "Sorcery"));
    let has_spell = face
        .abilities
        .iter()
        .any(|a| matches!(a, Ability::Spell { .. }));
    if has_spell && !is_spell {
        walker.at("abilities", |w| {
            w.problem("a Spell ability belongs to an instant or sorcery");
        });
    }
    if is_spell
        && !has_spell
        && status == ImplStatus::Full
        && !w17a_casting_does_something(&face.abilities)
    {
        walker.at("abilities", |w| {
            w.problem("an instant or sorcery needs a Spell ability");
        });
    }
    let planeswalker = types.contains(&"Planeswalker");
    let length = shown.oracle_text.chars().count();
    for (i, ability) in face.abilities.iter().enumerate() {
        walker.at(format!("abilities[{i}]"), |w| match ability {
            Ability::Loyalty { .. } if !planeswalker => {
                w.problem("a Loyalty ability belongs to a planeswalker");
            }
            Ability::Keyword(Keyword::Enchant(_) | Keyword::EnchantPlayer { .. })
                if !subtypes.contains(&"Aura") =>
            {
                w.problem("Enchant belongs to an Aura");
            }
            Ability::Manual { span, .. }
                if usize::try_from(span.end).map_or(true, |end| end > length) =>
            {
                w.problem(format!(
                    "the span ends past the oracle text ({length} characters)"
                ));
            }
            _ => {}
        });
    }
    // Rules written for another text are reported once, by the fingerprint.
    if face.oracle_fingerprint == now {
        walker.at("abilities", |w| {
            for finding in crate::causes::check_face(status, face, shown) {
                w.problem(finding);
            }
        });
    }
}

/// The other costs of an attack or block tax: permanents the payer sacrifices, returns or taps, a fixed number of each.
fn r6400_combat_cost(w: &mut Walker<'_>, cost: &[CostItem]) {
    if !cost.is_empty() {
        w.uses.insert("Rule.R6400CombatCost".to_owned());
    }
    for item in cost {
        match item {
            CostItem::Sacrifice { filter, count }
            | CostItem::ReturnToHand { filter, count }
            | CostItem::TapPermanents { filter, count } => {
                w.selector(filter);
                if !matches!(count, Amount::Fixed(n) if *n > 0) {
                    w.problem("a combat tax takes a fixed number of permanents, at least one");
                }
            }
            _ => w.problem("a combat tax sacrifices, returns or taps permanents"),
        }
    }
}

/// Whether a trigger waits for its own source to leave the battlefield.
fn mp5_leaves_itself(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::ZoneChange { what, from, .. } => {
            *what == Selector::this() && *from == Some(ZoneKind::Battlefield)
        }
        TriggerPattern::AnyOf(events) => events.iter().any(mp5_leaves_itself),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every rule of the structural checks is exercised by a small bad card, and a good one passes with the primitives it uses named.
    use super::*;
    use rstest::rstest;

    fn card(abilities: &str) -> Card {
        let json = format!(
            r#"{{"oracle_id":"4457ed35-7c10-48c8-9776-456485fdf070","name":"Test","impl_status":"Full","faces":[{{"name":"Test","oracle_fingerprint":"e3b0c44298fc1c149afbf4c8996fb924","abilities":[{abilities}]}}]}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    fn problems(abilities: &str) -> Vec<String> {
        let tokens: BTreeSet<String> = ["treasure".to_owned()].into();
        check_card(&card(abilities), &tokens)
            .into_iter()
            .map(|p| format!("{}: {}", p.path, p.message))
            .collect()
    }

    /// "When ~ enters, if you cast it from your hand" asks the permanent how it was cast (`WasCast`); `CastFrom` holds for
    /// a spell alone, so the trigger would never trigger.
    #[rstest]
    #[case::the_permanent(
        "ZoneChange",
        "Battlefield",
        r#"{"WasCast":{"by":"You","from":"Hand"}}"#,
        true
    )]
    #[case::a_spell_no_more("ZoneChange", "Battlefield", r#"{"CastFrom":"Hand"}"#, false)]
    #[case::not_from_there("ZoneChange", "Battlefield", r#"{"Not":{"CastFrom":"Hand"}}"#, false)]
    #[case::from_a_graveyard("ZoneChange", "Battlefield", r#"{"CastFrom":"Graveyard"}"#, false)]
    #[case::the_spell_itself("SpellCast", "", r#"{"CastFrom":"Hand"}"#, true)]
    fn clread14_a_permanent_is_asked_how_it_was_cast(
        #[case] event: &str,
        #[case] to: &str,
        #[case] asked: &str,
        #[case] good: bool,
    ) {
        let to = if to.is_empty() {
            String::new()
        } else {
            format!(r#","to":"{to}""#)
        };
        for condition in [
            format!(r#"{{"Matches":{{"subject":"This","selector":[{asked}]}}}}"#),
            format!(
                r#"{{"All":["YourTurn",{{"Matches":{{"subject":"This","selector":[{asked}]}}}}]}}"#
            ),
        ] {
            let found = problems(&format!(
                r#"{{"Triggered":{{"when":{{"{event}":{{"what":["This"]{to}}}}},"if":{condition},"effects":[{{"Draw":{{}}}}]}}}}"#
            ));
            assert_eq!(found.is_empty(), good, "{condition}: {found:?}");
        }
    }

    /// Mana added in either branch of a condition is a mana ability only as one `AddMana`; beside a target, for a trigger
    /// or with another step it is none (CR 605.1a).
    #[rstest]
    #[case::two_branches("", r#"[{"AddMana":{"mana":{"Fixed":["Green"]}}}]"#, false)]
    #[case::with_a_target(
        r#""targets":[{"what":"Player"}],"#,
        r#"[{"AddMana":{"mana":{"Fixed":["Green"]}}}]"#,
        true
    )]
    #[case::another_step("", r#"[{"Draw":{}}]"#, true)]
    fn clread14_mana_of_two_branches_is_one_addition(
        #[case] targets: &str,
        #[case] otherwise: &str,
        #[case] good: bool,
    ) {
        let found = problems(&format!(
            r#"{{"Activated":{{"cost":["Tap"],{targets}"effects":[{{"If":{{"condition":"YourTurn","then":[{{"AddMana":{{"mana":{{"AnyColor":1}}}}}}],"otherwise":{otherwise}}}}}]}}}}"#
        ));
        let told = found
            .iter()
            .any(|problem| problem.contains("uses the stack"));
        assert_eq!(!told, good, "{found:?}");
    }

    /// What an Aura that left was attached to is `Attached`; a live question finds nothing attached. A choice for each kind
    /// of counter says how many it puts.
    #[rstest]
    #[case::attached(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Destroy":{"what":"Attached"}}]}}"#,
        true
    )]
    #[case::has_attached_as_it_left(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Destroy":{"what":{"Each":[{"HasAttached":["This"]}]}}}]}}"#,
        false
    )]
    #[case::has_attached_as_it_enters(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Tap":{"what":{"Each":[{"HasAttached":["This"]}]}}}]}}"#,
        true
    )]
    #[case::a_kind_with_its_number(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"PutCountersOf":{"on":"This","of":"This","each":1,"per_kind":"May"}}]}}"#,
        true
    )]
    #[case::a_kind_without_a_number(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"PutCountersOf":{"on":"This","of":"This","per_kind":"May"}}]}}"#,
        false
    )]
    fn mp5_what_an_effect_could_not_find_is_a_problem(#[case] ability: &str, #[case] good: bool) {
        let found = problems(ability);
        assert_eq!(found.is_empty(), good, "{found:?}");
    }

    /// A card returned as an Aura whose given static ability gives abilities in turn is an effect's grant, as an
    /// `Effect::Continuous` one is; a printed static that does it is still refused.
    #[rstest]
    #[case::r109_returned_as_an_aura(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"R6502BattlefieldAs":{"becomes":[{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}]}}}]}}}}]}}"#,
        true
    )]
    #[case::r109_a_printed_static(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}]}}}]}}"#,
        false
    )]
    fn r109_a_nested_grant_is_an_effects_own(#[case] json: &str, #[case] valid: bool) {
        assert_eq!(problems(json).is_empty(), valid, "{:?}", problems(json));
    }

    /// The players of an event are taken together only in a batch, and only of damage, attacks or life lost.
    #[rstest]
    #[case::damage(
        r#"{"Batch":{"AllPlayers":{"DealsDamage":{"source":[],"to":"EachPlayer","combat":true}}}}"#,
        true
    )]
    #[case::outside_a_batch(
        r#"{"AllPlayers":{"DealsDamage":{"source":[],"to":"EachPlayer","combat":true}}}"#,
        false
    )]
    #[case::cards_drawn(r#"{"Batch":{"AllPlayers":{"Drew":{"who":"Opponents"}}}}"#, false)]
    fn rk2_all_players_are_of_a_batch_of_damage_attacks_or_life(
        #[case] when: &str,
        #[case] valid: bool,
    ) {
        let found = problems(&format!(
            r#"{{"Triggered":{{"when":{when},"effects":[{{"Draw":{{}}}}]}}}}"#
        ));
        assert_eq!(found.is_empty(), valid, "{found:?}");
    }

    /// A paid optional cost needs a keyword or an ability that gives one: teamwork expands into one, kicker counts apart.
    #[rstest]
    #[case::teamwork(r#"{"Keyword":{"Macro":{"name":"teamwork","amount":4}}},"#, true)]
    #[case::a_macro_without_a_cost(
        r#"{"Keyword":{"Macro":{"name":"bushido","amount":1}}},"#,
        false
    )]
    #[case::kicker(r#"{"Keyword":{"Kicker":"{1}"}},"#, false)]
    #[case::nothing("", false)]
    fn r5d_a_macro_keyword_gives_the_optional_cost_it_expands_into(
        #[case] keyword: &str,
        #[case] paid: bool,
    ) {
        let found = problems(&format!(
            r#"{keyword}{{"Spell":{{"effects":[{{"If":{{"condition":"AdditionalCostPaid","then":[{{"Draw":{{}}}}]}}}}]}}}}"#
        ));
        let refused = found
            .iter()
            .any(|p| p.contains("needs an `AdditionalCost`"));
        assert_eq!(refused, !paid, "{found:?}");
    }

    /// The cards a rule names: a search by name and a partner, as written; none for a card that names no card.
    #[rstest]
    #[case::search(r#"{"Spell":{"effects":[{"Search":{"filter":[{"Named":"Nissa's Chosen"}],"as":"found"}}]}}"#, &["Nissa's Chosen"])]
    #[case::no_name(r#"{"Spell":{"effects":[{"Draw":{}}]}}"#, &[])]
    fn r5d_named_cards_are_the_names_a_rule_writes(#[case] ability: &str, #[case] names: &[&str]) {
        let found: Vec<String> = named_cards(&card(ability)).into_iter().collect();
        assert_eq!(found, names);
    }

    const FOLLOWS_A_COUNTER: &str = r#"{"WhileHasCounter":{"Other":"vow"}}"#;

    /// Only a continuous effect follows a counter, and a search of several zones names each searchable zone once.
    #[rstest]
    #[case::a_rule_with_a_counter_duration(
        format!(r#"{{"Spell":{{"effects":[{{"Rule":{{"rule":{{"CantDraw":"You"}},"duration":{FOLLOWS_A_COUNTER}}}}}]}}}}"#),
        &["faces[0].abilities[0].Spell.effects[0].Rule.rule: only a continuous effect lasts for as long as the permanents it names have a counter"]
    )]
    #[case::a_shield_with_a_counter_duration(
        format!(r#"{{"Spell":{{"effects":[{{"Shield":{{"when":{{"Damage":{{"to":"You"}}}},"by":"Prevent","duration":{FOLLOWS_A_COUNTER}}}}}]}}}}"#),
        &["faces[0].abilities[0].Spell.effects[0].Shield: only a continuous effect lasts for as long as the permanents it names have a counter"]
    )]
    #[case::e15g_a_rule_until_paid(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"CantDraw":"You"},"duration":{"UntilPaid":"{W}"}}}]}}"#.to_owned(),
        &["faces[0].abilities[0].Spell.effects[0].Rule.rule: only a continuous effect lasts until its controller pays to end it"]
    )]
    #[case::a_permanent_that_prevents_only_the_next_damage(
        r#"{"Replacement":{"when":{"Damage":{"to":"You"}},"by":"PreventNext"}}"#.to_owned(),
        &["faces[0].abilities[0].Replacement: only a shield changes the next damage"]
    )]
    #[case::the_same_zone_twice(
        r#"{"Spell":{"effects":[{"Search":{"also":["Hand","Hand"],"filter":[],"as":"card"}}]}}"#.to_owned(),
        &["faces[0].abilities[0].Spell.effects[0].Search: a search of several zones names a library, hand, graveyard or exile, each once, and outside the game only after them"]
    )]
    #[case::the_zone_of_the_search_again(
        r#"{"Spell":{"effects":[{"Search":{"also":["Library"],"filter":[],"as":"card"}}]}}"#.to_owned(),
        &["faces[0].abilities[0].Spell.effects[0].Search: a search of several zones names a library, hand, graveyard or exile, each once, and outside the game only after them"]
    )]
    #[case::a_zone_nobody_searches(
        r#"{"Spell":{"effects":[{"Search":{"also":["Battlefield"],"filter":[],"as":"card"}}]}}"#.to_owned(),
        &["faces[0].abilities[0].Spell.effects[0].Search: a search of several zones names a library, hand, graveyard or exile, each once, and outside the game only after them"]
    )]
    #[case::a_table_cost(r#"{"AltCast":{"way":"Surge","cost":[{"Mana":"{R}"}]}}"#.to_owned(), &[])]
    #[case::a_free_cast_from_exile(r#"{"AltCast":{"way":"Warp","from":"Exile"}}"#.to_owned(), &[])]
    #[case::from_the_battlefield(
        r#"{"AltCast":{"way":"Warp","from":"Battlefield","cost":[{"Mana":"{R}"}]}}"#.to_owned(),
        &["faces[0].abilities[0].AltCast: a card is cast from a hand, a library, a graveyard, exile or the command zone"]
    )]
    #[case::a_way_that_adds_a_cost(
        r#"{"AltCast":{"way":"Retrace","cost":[{"Mana":"{R}"}]}}"#.to_owned(),
        &["faces[0].abilities[0].AltCast: this way adds a cost to the mana cost; an alternative cost replaces it"]
    )]
    #[case::an_empty_cost(
        r#"{"AltCast":{"way":"Warp","cost":[]}}"#.to_owned(),
        &["faces[0].abilities[0].AltCast: an alternative cost names what is paid; leave it out for a free cast"]
    )]
    fn a_counter_duration_and_a_search_of_several_zones_are_checked(
        #[case] ability: String,
        #[case] expected: &[&str],
    ) {
        assert_eq!(problems(&ability), expected);
    }

    #[rstest]
    #[case::conjure_into_a_hand(
        r#"{"Spell":{"effects":[{"Conjure":{"name":"Ponder","zone":"Hand"}}]}}"#,
        0
    )]
    #[case::conjure_into_exile(
        r#"{"Spell":{"effects":[{"Conjure":{"name":"Ponder","zone":"Exile"}}]}}"#,
        0
    )]
    #[case::conjure_onto_the_battlefield(
        r#"{"Spell":{"effects":[{"Conjure":{"name":"Ponder","zone":"Battlefield"}}]}}"#,
        1
    )]
    #[case::conjure_nothing(r#"{"Spell":{"effects":[{"Conjure":{"name":"","zone":"Hand"}}]}}"#, 1)]
    #[case::seek_a_land(r#"{"Spell":{"effects":[{"Seek":{"filter":[{"Type":"Land"}]}}]}}"#, 0)]
    fn conjure_names_a_card_and_a_zone_that_takes_new_cards(
        #[case] ability: &str,
        #[case] expected: usize,
    ) {
        assert_eq!(problems(ability).len(), expected, "{ability}");
    }

    #[rstest]
    #[case::a_granted_macro_keeps_its_target(
        r#"{"Activated":{"cost":"{1}","targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"duration":"UntilEndOfTurn","mods":[{"AddKeyword":{"Macro":{"amount":1,"name":"bushido"}}}]}}]}}"#,
        0
    )]
    #[case::a_target_used_by_nothing(
        r#"{"Activated":{"cost":"{1}","targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":"This","duration":"UntilEndOfTurn","mods":[{"AddKeyword":{"Macro":{"amount":1,"name":"bushido"}}}]}}]}}"#,
        1
    )]
    #[case::a_spell_cost(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"SpellCost":{"applies_to":["Spell",{"ControlledBy":"Opponents"}],"change":"Increase","mana":"{1}"}},"duration":"UntilYourNextTurn"}}]}}"#,
        0
    )]
    #[case::a_spell_cost_of_no_spells(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"SpellCost":{"applies_to":[{"Type":"Creature"}],"change":"Increase","mana":"{1}"}},"duration":"UntilEndOfTurn"}}]}}"#,
        1
    )]
    #[case::a_spell_cost_by_x(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"SpellCost":{"applies_to":["Spell"],"change":"Reduce","mana":"{X}"}},"duration":"UntilEndOfTurn"}}]}}"#,
        1
    )]
    fn g10d_granted_macros_and_spell_costs(#[case] ability: &str, #[case] expected: usize) {
        assert_eq!(problems(ability).len(), expected, "{:?}", problems(ability));
    }

    #[rstest]
    #[case::a_choice_of_two(r#""dice":2,"choose":true,"results":[]"#, 0)]
    #[case::one_die_with_no_table(r#""results":[]"#, 0)]
    #[case::two_dice_read_together(r#""dice":2,"results":[]"#, 0)]
    #[case::two_dice_read_together_with_a_table(
        r#""dice":2,"results":[{"from":1,"effects":[{"Draw":{}}]}]"#,
        1
    )]
    #[case::a_choice_of_one_die(r#""choose":true,"results":[]"#, 1)]
    #[case::a_choice_with_a_table(
        r#""dice":2,"choose":true,"results":[{"from":1,"effects":[{"Draw":{}}]}]"#,
        1
    )]
    fn c11e_several_dice_have_no_table(#[case] fields: &str, #[case] expected: usize) {
        let json = format!(
            r#"{{"Spell":{{"effects":[{{"RollDice":{{"sides":6,{fields}}}}},{{"Draw":{{"count":{{"DieResult":"Chosen"}}}}}}]}}}}"#
        );
        assert_eq!(problems(&json).len(), expected, "{json}");
    }

    #[rstest]
    #[case::a_copy_of_a_spell(r#"{"CopySpell":{"what":"This","except":["ThisAbility"]}}"#, true)]
    #[case::a_token_copy(
        r#"{"CreateToken":{"token":{"CopyOf":{"of":"This","except":["ThisAbility"]}}}}"#,
        true
    )]
    #[case::a_permanent_becoming_a_copy(r#"{"BecomeCopy":{"what":"This","of":"This","duration":"Forever","except":["ThisAbility"]}}"#, false)]
    fn keeping_its_own_ability_is_refused_where_the_engine_does_not_play_it(
        #[case] effect: &str,
        #[case] refused: bool,
    ) {
        let json = format!(r#"{{"Spell":{{"effects":[{effect}]}}}}"#);
        let found = problems(&json);
        assert_eq!(
            found.iter().any(|p| p.contains(THIS_ABILITY_BECOMES_ONLY)),
            refused,
            "{found:?}"
        );
    }

    /// A reflexive trigger sees the numbers its resolution kept, as it sees the names it bound.
    #[rstest]
    #[case::kept_before(r#"[{"Let":{"as":"n","amount":2}},{"Reflexive":{"effects":[{"GainLife":{"amount":{"Bound":"n"}}}]}}]"#, 0)]
    #[case::never_kept(
        r#"[{"Reflexive":{"effects":[{"GainLife":{"amount":{"Bound":"n"}}}]}}]"#,
        1
    )]
    fn g8b_a_reflexive_trigger_reads_a_number_kept_before_it(
        #[case] effects: &str,
        #[case] found: usize,
    ) {
        let json = format!(r#"{{"Spell":{{"effects":{effects}}}}}"#);
        assert_eq!(problems(&json).len(), found, "{json}");
    }

    #[test]
    fn a_good_ability_passes_and_names_what_it_uses() {
        let json = r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}"#;
        assert_eq!(problems(json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(json).unwrap();
        assert_eq!(
            used_primitives(&ability),
            ["Ability.Spell", "Effect.DealDamage"]
                .map(String::from)
                .into()
        );
    }

    #[test]
    fn a_cost_modifier_changes_the_cost_by_fixed_mana_and_never_by_an_x() {
        let json = r#"{"CostModifier":{"applies_to":["Spell"],"change":"Reduce","mana":"{X}"}}"#;
        let found = problems(json);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("not by an {X}"), "{found:?}");
    }

    #[rstest]
    #[case::spells_cost_life(r#"{"CostModifier":{"applies_to":["Spell",{"Targeting":["This"]}],"change":"Increase","mana":"{0}","life":3}}"#, true)]
    #[case::a_reduction_of_life(
        r#"{"CostModifier":{"applies_to":["Spell"],"change":"Reduce","mana":"{0}","life":3}}"#,
        false
    )]
    #[case::life_of_an_ability(r#"{"CostModifier":{"applies_to":[{"Type":"Creature"}],"change":"Increase","mana":"{0}","life":1,"activating":"Any"}}"#, false)]
    fn ep25_life_is_added_only_to_the_cost_of_spells(#[case] json: &str, #[case] valid: bool) {
        let found = problems(json);
        assert_eq!(found.is_empty(), valid, "{found:?}");
    }

    #[rstest]
    #[case::plain_activation(r#"{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.Tap", "Effect.Draw"])]
    #[case::at_sorcery_speed(r#"{"Activated":{"cost":["Tap"],"timing":"Sorcery","effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Ability.Sorcery", "Cost.Tap", "Effect.Draw"])]
    #[case::once_a_turn(r#"{"Activated":{"cost":["Tap"],"limit":"OncePerTurn","effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Ability.Limit", "Cost.Tap", "Effect.Draw"])]
    #[case::from_the_graveyard(r#"{"Activated":{"cost":"{1}","from":"Graveyard","effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Ability.From", "Cost.Mana", "Effect.Draw"])]
    #[case::exiling_the_source_from_the_graveyard(r#"{"Activated":{"cost":[{"Mana":"{3}{G}{G}"},"ExileSelf"],"from":"Graveyard","effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Ability.From", "Cost.ExileSelf", "Cost.Mana", "Effect.Draw"])]
    #[case::exiling_the_source_from_the_battlefield(r#"{"Activated":{"cost":["ExileSelf"],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.ExileSelf", "Effect.Draw"])]
    #[case::discarding_the_source_from_a_hand(r#"{"Activated":{"cost":[{"Mana":"{U/R}{U/R}"},"DiscardSelf"],"from":"Hand","effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Ability.From", "Cost.DiscardSelf", "Cost.Mana", "Effect.Draw"])]
    #[case::from_the_command_zone(r#"{"Activated":{"cost":"{2}","from":"Command","effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Ability.From", "Cost.Mana", "Effect.Draw"])]
    #[case::a_mana_ability_from_the_graveyard(r#"{"Activated":{"cost":"{1}","from":"Graveyard","effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#, &["Ability.Activated", "Ability.From", "Ability.ManaAbility.From", "Ability.ManaAbility.Other", "Cost.Mana", "Effect.AddMana"])]
    #[case::a_state_trigger(r#"{"Triggered":{"when":{"State":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Island"},{"ControlledBy":"You"}]},"op":"Eq","right":0}}}},"effects":[{"Sacrifice":{"filter":["This"]}}]}}"#, &["Ability.Triggered", "Effect.Sacrifice", "Trigger.State"])]
    #[case::a_state_trigger_from_a_hand(r#"{"Triggered":{"when":{"State":{"condition":{"Compare":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"op":"Eq","right":0}}}},"from":"Hand","effects":[{"Draw":{}}]}}"#, &["Ability.Triggered", "Ability.From", "Effect.Draw", "Trigger.State"])]
    #[case::a_static_ability_from_the_graveyard(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Compare":{"left":{"Count":[{"Subtype":"Mountain"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},"from":"Graveyard"}}"#, &["Ability.Static", "Ability.From", "Keyword.Haste", "Mod.AddKeyword"])]
    #[case::trigger_from_the_graveyard(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"limit":"OncePerTurn","from":"Graveyard","effects":[{"Draw":{}}]}}"#, &["Ability.Triggered", "Ability.Limit", "Ability.From", "Effect.Draw", "Trigger.StepBegins"])]
    #[case::a_cast_permission_with_added_costs(r#"{"Rule":{"rule":{"MayCast":{"what":["This"],"from":"Graveyard","additional":[{"PayLife":3},{"Discard":{}}]}},"from":"Graveyard"}}"#, &["Ability.From", "Ability.Rule", "Cost.Discard", "Cost.PayLife", "Rule.MayCast"])]
    #[case::ep27_cast_itself_with_flash_from_a_hand(r#"{"Rule":{"rule":{"MayCast":{"what":["This"],"flash":true}},"condition":"YourTurn","from":"Hand"}}"#, &["Ability.From", "Ability.Rule", "Rule.MayCast"])]
    #[case::affinity_given_to_spells(r#"{"Static":{"affected":{"Each":["Spell",{"Type":"Enchantment"}]},"mods":[{"AddKeyword":{"Affinity":[{"Subtype":"Aura"}]}}]}}"#, &["Ability.Static", "Ability.Static.SpellKeywords", "Keyword.Affinity", "Mod.AddKeyword"])]
    #[case::a_discard_of_your_choice(r#"{"Spell":{"effects":[{"Discard":{"count":2}}]}}"#, &["Ability.Spell", "Effect.Discard"])]
    #[case::a_choice_with_different_powers(r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"}]},"count":{"min":0,"max":null},"as":"chosen","differ":"DifferentPowers"}}]}}"#, &["Ability.Spell", "Effect.Choose", "Effect.Choose.Differ"])]
    #[case::a_discard_at_random(r#"{"Spell":{"effects":[{"Discard":{"random":true}}]}}"#, &["Ability.Spell", "Effect.Discard", "Effect.Discard.Random"])]
    #[case::r5505_a_player_controlled_by_another(r#"{"Spell":{"targets":[{"what":"Player"},{"what":"Player"}],"effects":[{"ControlPlayer":{"who":{"Target":1},"by":{"Target":0}}}]}}"#, &["Ability.Spell", "Effect.ControlPlayer", "Effect.ControlPlayer.By"])]
    #[case::r5518_dice_keeping_the_highest(r#"{"Spell":{"effects":[{"RollDice":{"sides":20,"highest":2,"results":[]}}]}}"#, &["Ability.Spell", "Effect.RollDice", "Effect.RollDice.Highest"])]
    #[case::a_discard_of_matching_cards(r#"{"Spell":{"effects":[{"Discard":{"filter":[{"Type":"Creature"}]}}]}}"#, &["Ability.Spell", "Effect.Discard", "Effect.Discard.Filter"])]
    #[case::a_move_to_the_hand(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":"Hand"}}]}}"#, &["Ability.Spell", "Effect.Move"])]
    #[case::a_move_to_the_top_of_a_library(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#, &["Ability.Spell", "Effect.Move"])]
    #[case::a_move_shuffled_in(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Library":{"place":"Shuffled","order":"Random"}}}}]}}"#, &["Ability.Spell", "Effect.Move"])]
    #[case::a_move_beneath_the_top_of_a_library(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Library":{"place":{"Below":2}}}}}]}}"#, &["Ability.Spell", "Effect.Move"])]
    #[case::a_move_beneath_the_top_in_a_random_order(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Library":{"place":{"Below":2},"order":"Random"}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Random.Below"])]
    #[case::a_move_to_the_command_zone(r#"{"Spell":{"effects":[{"Move":{"what":{"Each":["Commander"]},"to":"Command"}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Command"])]
    #[case::a_move_to_the_battlefield_attached(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Move":{"what":"This","to":{"BattlefieldAttached":{"to":{"Target":0}}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Battlefield", "Effect.Move.Attached"])]
    #[case::a_move_to_the_battlefield(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Battlefield":{}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Battlefield"])]
    #[case::r5515_a_move_attached_to_a_player_transformed(r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Move":{"what":"This","to":{"BattlefieldAttached":{"to":{"Target":0},"transformed":true,"under":"You"}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Battlefield", "Effect.Move.Attached", "Effect.Move.Transformed"])]
    #[case::r5515_a_move_enchanting_only_creatures(r#"{"Spell":{"effects":[{"Move":{"what":{"Each":[{"Subtype":"Aura"},{"In":"Graveyard"},{"OwnedBy":"You"}]},"to":{"BattlefieldEnchanting":{"only":[{"Type":"Creature"}]}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Battlefield", "Effect.Move.Enchanting"])]
    #[case::a_cast_for_more(r#"{"Spell":{"effects":[{"Exile":{"what":"This","as":"card"}},{"CastFromZone":{"what":{"Bound":"card"},"additional":"{R}{R}"}}]}}"#, &["Ability.Spell", "Cost.Mana", "Effect.CastFromZone", "Effect.Exile"])]
    #[case::a_rule_while_a_card_is_on_top(r#"{"Spell":{"effects":[{"Bind":{"what":{"Each":[{"In":"Library"},{"OwnedBy":"You"},"TopOfLibrary"]},"as":"top"}},{"Rule":{"rule":{"RevealTop":"You"},"duration":{"R611WhileOnTop":{"Bound":"top"}}}}]}}"#, &["Ability.Spell", "Effect.Bind", "Effect.Rule", "Pred.TopOfLibrary", "Rule.Duration.R611WhileOnTop", "Rule.RevealTop"])]
    #[case::a_cast_transformed(r#"{"Spell":{"effects":[{"Exile":{"what":"This","as":"card"}},{"CastFromZone":{"what":{"Bound":"card"},"free":true,"transformed":true}}]}}"#, &["Ability.Spell", "Effect.Exile", "Effect.CastFromZone", "Effect.CastFromZone.Transformed"])]
    #[case::a_move_to_the_battlefield_transformed(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Battlefield":{"transformed":true}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Battlefield", "Effect.Move.Transformed"])]
    #[case::a_move_to_the_top_in_a_random_order(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Library":{"place":"Top","order":"Random"}}}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Move.Random.Top"])]
    #[case::a_move_to_the_bottom_in_a_random_order(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#, &["Ability.Spell", "Effect.Move"])]
    #[case::a_named_token_brings_its_own_abilities(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Named":"treasure"}}}]}}"#, &["Ability.Activated", "Ability.Spell", "Cost.SacrificeSelf", "Cost.Tap", "Effect.AddMana", "Effect.CreateToken"])]
    #[case::an_inline_token_with_an_ability(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Gem","types":["Artifact"],"abilities":[{"Activated":{"cost":["Tap","SacrificeSelf"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}]}},"count":2,"tapped":true}}]}}"#, &["Ability.Activated", "Ability.Spell", "Cost.SacrificeSelf", "Cost.Tap", "Effect.AddMana", "Effect.CreateToken"])]
    #[case::a_copy_of_an_object(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This"}}}}]}}"#, &["Ability.Spell", "Effect.CreateToken", "Effect.CreateToken.Copy"])]
    #[case::a_copy_of_a_spell(r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"CopySpell":{"what":{"Target":0},"new_targets":true}}]}}"#, &["Ability.Spell", "Effect.CopySpell"])]
    #[case::a_copy_of_a_spell_with_an_exception_that_runs(r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"CopySpell":{"what":{"Target":0},"except":[{"SetColors":["Red"]}]}}]}}"#, &["Ability.Spell", "Effect.CopySpell", "Mod.SetColors"])]
    #[case::a_copy_of_a_spell_with_an_exception_that_waits(r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"CopySpell":{"what":{"Target":0},"except":["SwitchPT"]}}]}}"#, &["Ability.Spell", "Copy.Except.SwitchPT", "Effect.CopySpell", "Mod.SwitchPT"])]
    #[case::a_copy_of_an_ability(r#"{"Spell":{"targets":[{"what":{"Object":[{"Ability":"Triggered"}]}}],"effects":[{"CopyAbility":{"what":{"Target":0}}}]}}"#, &["Ability.Spell", "Effect.CopyAbility"])]
    #[case::a_copy_until_end_of_turn(r#"{"Spell":{"effects":[{"BecomeCopy":{"what":"This","of":"This","duration":"UntilEndOfTurn"}}]}}"#, &["Ability.Spell", "Effect.BecomeCopy"])]
    #[case::a_copy_without_end(r#"{"Spell":{"effects":[{"BecomeCopy":{"what":"This","of":"This","duration":"Forever"}}]}}"#, &["Ability.Spell", "Effect.BecomeCopy"])]
    #[case::a_copy_that_ends_with_another_duration(r#"{"Spell":{"effects":[{"BecomeCopy":{"what":"This","of":"This","duration":"UntilYourNextTurn"}}]}}"#, &["Ability.Spell", "Copy.Duration.UntilYourNextTurn", "Effect.BecomeCopy"])]
    #[case::bushido_is_a_macro(r#"{"Keyword":{"Macro":{"name":"bushido","amount":2}}}"#, &["Ability.Triggered", "Effect.Continuous", "Keyword.Macro", "Mod.ModifyPT", "Trigger.AnyOf", "Trigger.BecomesBlocked", "Trigger.Blocks"])]
    #[case::modular_is_a_macro(r#"{"Keyword":{"Macro":{"name":"modular","amount":2}}}"#, &["Ability.Replacement", "Ability.Triggered", "Effect.May", "Effect.PutCounters", "Keyword.Macro", "ReplaceBy.WithCounters", "ReplaceWhen.Enters", "Trigger.ZoneChange"])]
    #[case::mobilize_is_a_macro(r#"{"Keyword":{"Macro":{"name":"mobilize","amount":2}}}"#, &["Ability.Triggered", "Effect.CreateToken", "Effect.DelayedTrigger", "Effect.Sacrifice", "Keyword.Macro", "Trigger.Attacks", "Trigger.StepBegins"])]
    #[case::a_modal_chosen_by_an_opponent(r#"{"Spell":{"effects":[{"Modal":{"who":"Opponents","modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]}}"#, &["Ability.Spell", "Effect.Draw", "Effect.GainLife", "Effect.Modal", "Effect.Modal.Who"])]
    #[case::a_milled_card_named(r#"{"Spell":{"effects":[{"Mill":{"count":2,"as":"m"}},{"Move":{"what":{"Bound":"m"},"to":"Hand"}}]}}"#, &["Ability.Spell", "Effect.Mill", "Effect.Move"])]
    #[case::a_sacrifice_named(r#"{"Spell":{"effects":[{"Sacrifice":{"filter":[],"as":"s"}},{"Move":{"what":{"Bound":"s"},"to":"Hand"}}]}}"#, &["Ability.Spell", "Effect.Move", "Effect.Sacrifice"])]
    #[case::a_destroy_named(r#"{"Spell":{"effects":[{"Destroy":{"what":"This","as":"d"}},{"Move":{"what":{"Bound":"d"},"to":"Hand"}}]}}"#, &["Ability.Spell", "Effect.Destroy", "Effect.Move"])]
    #[case::a_move_named(r#"{"Spell":{"effects":[{"Move":{"what":"This","to":"Graveyard","as":"g"}},{"Move":{"what":{"Bound":"g"},"to":"Hand"}}]}}"#, &["Ability.Spell", "Effect.Move"])]
    #[case::a_kept_number(r#"{"Spell":{"effects":[{"Let":{"as":"n","amount":2}},{"GainLife":{"amount":{"Bound":"n"}}}]}}"#, &["Ability.Spell", "Effect.GainLife", "Effect.Let"])]
    #[case::storm_is_a_keyword(r#"{"Keyword":"Storm"}"#, &["Keyword.Storm"])]
    #[case::a_copy_with_the_exceptions_the_values_keep(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"AddKeyword":"Haste"},{"AddSubtype":"Zombie"},{"SetColors":["Blue"]},{"SetPT":{"power":1,"toughness":1}}]}}}}]}}"#, &["Ability.Spell", "Effect.CreateToken", "Effect.CreateToken.Copy", "Keyword.Haste", "Mod.AddKeyword", "Mod.AddSubtype", "Mod.SetColors", "Mod.SetPT"])]
    #[case::a_copy_with_an_exception_that_waits(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":["SwitchPT"]}}}}]}}"#, &["Ability.Spell", "Copy.Except.SwitchPT", "Effect.CreateToken", "Effect.CreateToken.Copy", "Mod.SwitchPT"])]
    #[case::ep23_a_token_copy_sized_by_amounts(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"SetPT":{"power":{"Half":{"of":{"Stat":{"of":"This","stat":"Power"}},"up":true}},"toughness":1}}]}}}}]}}"#, &["Ability.Spell", "Copy.Except.SetPT.Amount", "Effect.CreateToken", "Effect.CreateToken.Copy", "Mod.SetPT"])]
    #[case::ep23_a_token_copy_of_fixed_size(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"SetPT":{"power":1,"toughness":1}}]}}}}]}}"#, &["Ability.Spell", "Effect.CreateToken", "Effect.CreateToken.Copy", "Mod.SetPT"])]
    #[case::a_chosen_value(r#"{"Spell":{"effects":[{"ChooseValue":{"kind":"Color","as":"it"}},{"GainLife":{"amount":{"Count":[{"ChosenAs":"it"}]}}}]}}"#, &["Ability.Spell", "Effect.ChooseValue", "Effect.GainLife"])]
    #[case::a_chosen_word(r#"{"Spell":{"effects":[{"ChooseValue":{"kind":{"Options":["a","b"]},"as":"it"}},{"If":{"condition":{"ChosenWord":{"name":"it","word":"a"}},"then":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Condition.ChosenWord", "Effect.ChooseValue", "Effect.Draw", "Effect.If"])]
    #[case::a_search_of_another_library(r#"{"Spell":{"effects":[{"Search":{"of":{"Target":0},"filter":[],"as":"it"}}],"targets":[{"what":"Opponent"}]}}"#, &["Ability.Spell", "Effect.Search", "Search.Of"])]
    #[case::populate(r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},"Token",{"ControlledBy":"You"}]},"as":"token"}},{"CreateToken":{"token":{"CopyOf":{"of":{"Bound":"token"}}}}}]}}"#, &["Ability.Spell", "Effect.Choose", "Effect.CreateToken", "Effect.CreateToken.Copy"])]
    #[case::a_copy_that_is_exiled_at_the_end_step(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"AddKeyword":"Haste"}]}},"as":"copy"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Exile":{"what":{"Bound":"copy"}}}]}}]}}"#, &["Ability.Spell", "Effect.CreateToken", "Effect.CreateToken.Copy", "Effect.DelayedTrigger", "Effect.Exile", "Keyword.Haste", "Mod.AddKeyword", "Trigger.StepBegins"])]
    #[case::enters_as_a_copy(r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsCopy":{"of":[{"Type":"Creature"}],"except":[{"AddSubtype":"Illusion"}]}}}}"#, &["Ability.Replacement", "Mod.AddSubtype", "ReplaceBy.AsCopy", "ReplaceWhen.Enters"])]
    #[case::a_cost_that_sacrifices_a_permanent(r#"{"Activated":{"cost":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.Sacrifice", "Effect.Draw"])]
    #[case::a_cost_that_sacrifices_the_source(r#"{"Activated":{"cost":["SacrificeSelf"],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.SacrificeSelf", "Effect.Draw"])]
    #[case::a_clue_pays_mana_and_sacrifices_itself(r#"{"Activated":{"cost":[{"Mana":"{2}"},"SacrificeSelf"],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.Mana", "Cost.SacrificeSelf", "Effect.Draw"])]
    #[case::ward_paid_with_mana(r#"{"Keyword":{"Ward":"{2}"}}"#, &["Cost.Mana", "Keyword.Ward"])]
    #[case::ward_paid_by_sacrificing_the_source(r#"{"Keyword":{"Ward":["SacrificeSelf"]}}"#, &["Cost.SacrificeSelf", "Effect.Pay.SacrificeSelf", "Keyword.Ward"])]
    #[case::a_payment_that_exiles_the_source(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":["ExileSelf"]}}]}}"#, &["Ability.Triggered", "Cost.ExileSelf", "Effect.Pay", "Effect.Pay.ExileSelf", "Trigger.StepBegins"])]
    #[case::a_payment_that_discards_the_source(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":["DiscardSelf"]}}]}}"#, &["Ability.Triggered", "Cost.DiscardSelf", "Effect.Pay", "Effect.Pay.DiscardSelf", "Trigger.StepBegins"])]
    #[case::a_payment_that_sacrifices_the_source(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":["SacrificeSelf"]}}]}}"#, &["Ability.Triggered", "Cost.SacrificeSelf", "Effect.Pay", "Effect.Pay.SacrificeSelf", "Trigger.StepBegins"])]
    #[case::an_x_in_the_cost_of_a_spell_is_read_by_its_effects(r#"{"Spell":{"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Spell", "Effect.Draw"])]
    #[case::an_x_in_the_mana_of_an_ability_is_read_by_its_effects(r#"{"Activated":{"cost":"{X}{G}","effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Activated", "Cost.Mana", "Cost.Mana.X", "Effect.Draw"])]
    #[case::a_mode_picked_at_random(r#"{"Spell":{"effects":[{"Modal":{"at_random":true,"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]}}"#, &["Ability.Spell", "Effect.Draw", "Effect.GainLife", "Effect.Modal", "Effect.Modal.AtRandom"])]
    #[case::a_mode_not_chosen_twice_in_a_turn(r#"{"Spell":{"effects":[{"Modal":{"once_each_turn":true,"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]}}"#, &["Ability.Spell", "Effect.Draw", "Effect.GainLife", "Effect.Modal", "Effect.Modal.OnceEachTurn"])]
    #[case::c11d_a_mode_not_chosen_ever(r#"{"Spell":{"effects":[{"Modal":{"once_ever":true,"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]}}"#, &["Ability.Spell", "Effect.Draw", "Effect.GainLife", "Effect.Modal", "Effect.Modal.OnceEver"])]
    #[case::an_x_beside_a_tap(r#"{"Activated":{"cost":[{"Mana":"{X}{R}{G}"},"Tap"],"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Activated", "Cost.Mana", "Cost.Mana.X", "Cost.Tap", "Effect.Draw"])]
    #[case::an_exile_until_the_source_leaves(r#"{"Spell":{"effects":[{"Exile":{"what":"This","duration":"WhileSourceOnBattlefield"}}]}}"#, &["Ability.Spell", "Effect.Exile"])]
    #[case::a_control_for_as_long_as_you_control_the_source(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"WhileYouControlSource"}}]}}"#, &["Ability.Triggered", "Duration.WhileYouControlSource", "Effect.Continuous", "Mod.SetController", "Trigger.ZoneChange"])]
    #[case::a_rule_for_as_long_as_you_control_the_source(r#"{"Spell":{"effects":[{"Rule":{"rule":{"CantDraw":"You"},"duration":"WhileYouControlSource"}}]}}"#, &["Ability.Spell", "Effect.Rule", "Rule.CantDraw", "Rule.Duration.WhileYouControlSource"])]
    #[case::a_continuous_effect_for_as_long_as_it_has_a_counter(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":["CantAttack"],"duration":{"WhileHasCounter":{"Other":"vow"}}}}]}}"#, &["Ability.Spell", "Duration.WhileHasCounter", "Effect.Continuous", "Mod.CantAttack"])]
    #[case::a_search_of_several_zones(r#"{"Spell":{"effects":[{"Search":{"also":["Hand","Graveyard"],"filter":[{"Subtype":"Rune"}],"as":"rune"}}]}}"#, &["Ability.Spell", "Effect.Search", "Search.Zones"])]
    #[case::a_condition_on_a_search_of_the_library(r#"{"Spell":{"effects":[{"Search":{"filter":[],"as":"card"}},{"If":{"condition":{"Searched":{"zone":"Library"}},"then":[{"Shuffle":{}}]}}]}}"#, &["Ability.Spell", "Condition.Searched", "Effect.If", "Effect.Search", "Effect.Shuffle"])]
    #[case::an_exile_with_another_duration(r#"{"Spell":{"effects":[{"Exile":{"what":"This","duration":"UntilYourNextTurn"}}]}}"#, &["Ability.Spell", "Effect.Exile", "Exile.Duration.UntilYourNextTurn"])]
    #[case::mana_spent_to_cast(r#"{"Spell":{"effects":[{"If":{"condition":{"ManaSpent":"Red"},"then":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Condition.ManaSpent", "Effect.Draw", "Effect.If"])]
    #[case::r115_a_choice_of_costs_in_an_activation(r#"{"Activated":{"cost":[{"Mana":"{3}"},"Tap",{"OneOf":[[{"Sacrifice":{"filter":[{"Type":"Artifact"}]}}],[{"Discard":{"filter":[{"Not":{"Type":"Land"}}]}}]]}],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.Discard", "Cost.Mana", "Cost.OneOf.Activated", "Cost.Sacrifice", "Cost.Tap", "Effect.Draw"])]
    #[case::r281_a_payment_of_one_of_two_costs(r#"{"Spell":{"effects":[{"Pay":{"who":"Opponents","cost":[{"OneOf":[[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],[{"PayLife":3}]]}],"unpaid":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Cost.OneOf.Pay", "Cost.PayLife", "Cost.Sacrifice", "Effect.Draw", "Effect.Pay"])]
    #[case::r281_one_of_two_costs_paid_twice_is_elsewhere(r#"{"Spell":{"effects":[{"Pay":{"who":"Opponents","times":2,"cost":[{"OneOf":[[{"Discard":{}}],[{"PayLife":3}]]}],"unpaid":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Cost.Discard", "Cost.OneOf.Elsewhere", "Cost.PayLife", "Effect.Draw", "Effect.Pay"])]
    #[case::r281_one_of_two_costs_beside_another_part_is_elsewhere(r#"{"Spell":{"effects":[{"Pay":{"who":"Opponents","cost":[{"Mana":"{1}"},{"OneOf":[[{"Discard":{}}],[{"PayLife":3}]]}],"unpaid":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Cost.Discard", "Cost.Mana", "Cost.OneOf.Elsewhere", "Cost.PayLife", "Effect.Draw", "Effect.Pay"])]
    #[case::an_x_that_the_ability_never_announced(r#"{"Activated":{"cost":["Tap"],"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Activated", "Amount.X.Elsewhere", "Cost.Tap", "Effect.Draw"])]
    #[case::an_x_in_a_triggered_ability(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Draw", "Trigger.StepBegins"])]
    #[case::an_x_in_a_delayed_trigger_the_spell_leaves_behind(r#"{"Spell":{"effects":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Draw":{"count":"X"}}]}}]}}"#, &["Ability.Spell", "Effect.DelayedTrigger", "Effect.Draw", "Trigger.StepBegins"])]
    #[case::an_x_in_a_delayed_trigger_an_ability_without_x_leaves_behind(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"Draw":{"count":"X"}}]}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.DelayedTrigger", "Effect.Draw", "Trigger.StepBegins"])]
    #[case::an_x_in_the_enters_trigger_of_the_card(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Effect.Draw", "Trigger.ZoneChange"])]
    #[case::an_x_in_the_dies_trigger_of_the_card(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Draw", "Trigger.ZoneChange"])]
    #[case::an_x_in_the_enters_trigger_of_another_card(r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other"],"to":"Battlefield"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Draw", "Trigger.ZoneChange"])]
    #[case::an_x_in_the_intervening_if_of_the_enters_trigger(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"if":{"Compare":{"left":"X","op":"Ge","right":5}},"effects":[{"Draw":{}}]}}"#, &["Ability.Triggered", "Effect.Draw", "Trigger.ZoneChange"])]
    #[case::an_x_in_the_intervening_if_of_another_trigger(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":"X","op":"Ge","right":5}},"effects":[{"Draw":{}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Draw", "Trigger.StepBegins"])]
    #[case::an_x_in_the_intervening_if_of_the_dies_trigger(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"if":{"Compare":{"left":"X","op":"Ge","right":5}},"effects":[{"Draw":{}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Draw", "Trigger.ZoneChange"])]
    #[case::an_x_in_the_cast_trigger_of_the_spell(r#"{"Triggered":{"when":{"SpellCast":{"what":["This"],"by":"You"}},"from":"Stack","effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.From", "Ability.Triggered", "Effect.Draw", "Trigger.SpellCast"])]
    #[case::l31b_life_of_any_amount(r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"Pay":{"cost":[{"PayLife":"X"}],"paid":[{"Draw":{"count":"X"}}]}}]}}"#, &["Ability.Triggered", "Cost.PayLife", "Effect.Draw", "Effect.Pay", "Effect.Pay.X.Life", "Trigger.StepBegins"])]
    #[case::an_x_in_the_trigger_on_another_spell_cast(r#"{"Triggered":{"when":{"SpellCast":{"by":"You"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Effect.Draw", "Trigger.SpellCast"])]
    #[case::an_x_in_the_counters_the_card_enters_with(r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":"X"}}}}"#, &["Ability.Replacement", "ReplaceBy.WithCounters", "ReplaceWhen.Enters"])]
    #[case::an_x_in_the_counters_another_card_enters_with(r#"{"Replacement":{"when":{"Enters":{"what":[{"Type":"Creature"},"Other"]}},"by":{"WithCounters":{"counter":"+1/+1","count":"X"}}}}"#, &["Ability.Replacement", "Amount.X.Elsewhere", "ReplaceBy.WithCounters", "ReplaceWhen.Enters"])]
    #[case::an_x_in_what_a_spell_targets(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":"X"}}]}}],"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}"#, &["Ability.Spell", "Effect.Destroy"])]
    #[case::an_x_in_what_an_enters_trigger_targets(r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":"X"}}]}}],"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}"#, &["Ability.Triggered", "Effect.Destroy", "Trigger.ZoneChange"])]
    #[case::an_x_in_what_another_trigger_targets(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":"X"}}]}}],"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Destroy", "Trigger.StepBegins"])]
    #[case::ep22_an_x_in_the_spell_s_own_cost_modifier(r#"{"CostModifier":{"applies_to":["This"],"change":"Reduce","mana":"{1}","per":"X"}}"#, &["Ability.CostModifier"])]
    #[case::ep22_an_x_in_a_modifier_of_other_spells(r#"{"CostModifier":{"applies_to":[{"Type":"Creature"}],"change":"Reduce","mana":"{1}","per":"X"}}"#, &["Ability.CostModifier", "Amount.X.Elsewhere"])]
    #[case::an_x_in_a_loyalty_ability_that_removes_no_x(r#"{"Loyalty":{"cost":{"Minus":2},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Loyalty", "Amount.X.Elsewhere", "Effect.Draw"])]
    #[case::an_x_in_the_effects_of_a_loyalty_ability_that_removes_x(r#"{"Loyalty":{"cost":"MinusX","effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Loyalty", "Cost.Loyalty.X", "Effect.Draw"])]
    #[case::an_x_in_the_ability_a_token_carries(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Gem","types":["Artifact"],"abilities":[{"Activated":{"cost":["Tap"],"effects":[{"Draw":{"count":"X"}}]}}]}}}}]}}"#, &["Ability.Activated", "Ability.Spell", "Amount.X.Elsewhere", "Cost.Tap", "Effect.CreateToken", "Effect.Draw"])]
    #[case::r306c_counted_damage_an_opponent_takes(r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":[{"DamageToYou":{"Counters":{"on":"This","counter":"+1/+1"}}}],"unpaid":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}]}}"#, &["Ability.Triggered", "Cost.DamageToYou", "Effect.DealDamage", "Effect.Pay", "Effect.Pay.Counted", "Trigger.Attacks"])]
    #[case::c6_eg_counted_life_in_an_effect(r#"{"Triggered":{"when":{"LifeGained":{"who":"You"}},"effects":[{"Pay":{"cost":[{"PayLife":"Triggering"}],"paid":[{"Draw":{"count":"Triggering"}}]}}]}}"#, &["Ability.Triggered", "Amount.Triggering", "Cost.PayLife", "Effect.Draw", "Effect.Pay", "Effect.Pay.Counted", "Trigger.LifeGained"])]
    #[case::r5514_counted_energy_in_an_effect(r#"{"Triggered":{"when":{"LifeGained":{"who":"You"}},"effects":[{"Pay":{"cost":[{"PayEnergy":"Triggering"}],"paid":[{"Draw":{}}]}}]}}"#, &["Ability.Triggered", "Amount.Triggering", "Cost.PayEnergy", "Effect.Draw", "Effect.Pay", "Effect.Pay.Counted", "Trigger.LifeGained"])]
    #[case::c6_eg_counted_life_in_a_cost(r#"{"Activated":{"cost":[{"PayLife":{"Life":"You"}}],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.PayLife", "Cost.PayLife.Counted.Activated", "Effect.Draw"])]
    #[case::r5g_discarding_your_hand_as_you_pay(r#"{"Spell":{"effects":[{"Pay":{"cost":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}],"paid":[{"Draw":{"count":2}}]}}]}}"#, &["Ability.Spell", "Cost.Discard", "Effect.Draw", "Effect.Pay", "Effect.Pay.Counted"])]
    #[case::r5g_another_player_discarding_your_hand_count(r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Pay":{"who":{"Target":0},"cost":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}],"unpaid":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Cost.Discard", "Cost.Discard.Counted", "Effect.Draw", "Effect.Pay"])]
    #[case::r5g_a_discard_counted_by_a_condition(r#"{"Spell":{"effects":[{"Pay":{"who":"Opponents","cost":[{"Discard":{"count":{"When":{"condition":"YourTurn","then":2,"otherwise":1}}}}],"unpaid":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Amount.When", "Cost.Discard", "Effect.Draw", "Effect.Pay", "Effect.Pay.Counted"])]
    #[case::e19_ward_of_life_equal_to_its_power(r#"{"Keyword":{"Ward":[{"PayLife":{"Stat":{"of":"This","stat":"Power"}}}]}}"#, &["Cost.PayLife", "Effect.Pay.Counted", "Keyword.Ward"])]
    #[case::e19_ward_of_a_blight(r#"{"Keyword":{"Ward":[{"Blight":2}]}}"#, &["Cost.Blight", "Keyword.Ward"])]
    #[case::r303c_a_spell_costing_the_hand_and_every_permanent(r#"{"AdditionalCost":{"cost":[{"Sacrifice":{"filter":[],"count":{"Count":[{"ControlledBy":"You"}]}}},{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}],"required":true}}"#, &["Ability.AdditionalCost", "Cost.Discard", "Cost.Discard.Hand", "Cost.Sacrifice", "Cost.Sacrifice.All"])]
    #[case::r303c_half_the_lands_is_counted(r#"{"AdditionalCost":{"cost":[{"Sacrifice":{"filter":[{"Type":"Land"}],"count":{"Half":{"of":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]},"up":true}}}}],"required":true}}"#, &["Ability.AdditionalCost", "Cost.Sacrifice", "Cost.Sacrifice.Counted.Required"])]
    #[case::r303c_all_of_another_kind_is_counted(r#"{"AdditionalCost":{"cost":[{"Sacrifice":{"filter":[{"Type":"Land"}],"count":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}],"required":true}}"#, &["Ability.AdditionalCost", "Cost.Sacrifice", "Cost.Sacrifice.Counted.Required"])]
    #[case::e19_ward_of_a_counted_discard(r#"{"Keyword":{"Ward":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}]}}"#, &["Cost.Discard", "Cost.Discard.Counted", "Keyword.Ward"])]
    #[case::r5g_untapping_the_source(r#"{"Activated":{"cost":["Untap"],"effects":[{"Draw":{}}]}}"#, &["Ability.Activated", "Cost.Untap", "Effect.Draw"])]
    #[case::r5g_untapping_in_a_payment(r#"{"Spell":{"effects":[{"Pay":{"cost":["Untap"],"paid":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Cost.Untap", "Cost.Untap.Elsewhere", "Effect.Draw", "Effect.Pay"])]
    #[case::a_payment_of_x_in_an_effect(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":"{X}"}}]}}"#, &["Ability.Triggered", "Cost.Mana", "Effect.Pay", "Effect.Pay.X", "Trigger.StepBegins"])]
    #[case::w6c_the_x_a_payment_announces(r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":"AnyTarget"}],"effects":[{"Pay":{"cost":"{X}{R}","paid":[{"DealDamage":{"to":{"Target":0},"amount":"X"}}]}}]}}"#, &["Ability.Triggered", "Cost.Mana", "Effect.DealDamage", "Effect.Pay", "Effect.Pay.X", "Trigger.Attacks"])]
    #[case::w6c_life_that_counts_x_in_a_payment(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"PayLife":"X"}]}}]}}"#, &["Ability.Triggered", "Cost.PayLife", "Effect.Pay", "Effect.Pay.X.Life", "Trigger.StepBegins"])]
    #[case::r110_a_number_chosen_as_a_cost(r#"{"AdditionalCost":{"cost":[{"R110ChooseNumber":{"least":0,"most":5}}],"required":true}}"#, &["Ability.AdditionalCost", "Cost.R110ChooseNumber"])]
    #[case::w6c_the_x_of_the_cycling_cost(r#"{"Triggered":{"when":{"Cycled":{"what":["This"],"by":"You"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Effect.Draw", "Trigger.Cycled"])]
    #[case::w6c_the_x_of_a_monstrosity(r#"{"Triggered":{"when":{"BecomesMonstrous":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":"X"}}],"effects":[{"Tap":{"what":{"Target":0}}}]}}"#, &["Ability.Triggered", "Effect.Tap", "Trigger.BecomesMonstrous"])]
    #[case::w6c_the_x_of_another_cards_cycling(r#"{"Triggered":{"when":{"Cycled":{"by":"You"}},"effects":[{"Draw":{"count":"X"}}]}}"#, &["Ability.Triggered", "Amount.X.Elsewhere", "Effect.Draw", "Trigger.Cycled"])]
    #[case::attaching_the_source_to_a_target(r#"{"Activated":{"cost":"{2}","timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Attach":{"what":"This","to":{"Target":0}}}]}}"#, &["Ability.Activated", "Ability.Sorcery", "Cost.Mana", "Effect.Attach"])]
    #[case::clread10_equip_costs_less_for_the_power_of_its_target(r#"{"Keyword":{"Equip":[{"Mana":"{10}"},{"Changed":{"change":"Reduce","mana":"{1}","per":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}]}}"#, &["Cost.Changed", "Cost.Mana", "Keyword.Equip"])]
    #[case::clread10_a_delayed_trigger_asks_about_the_one_who_did_it(r#"{"Spell":{"effects":[{"DelayedTrigger":{"when":{"Did":{"action":"Activated","who":"You"}},"intervening_if":{"Compare":{"left":{"CountOf":{"of":"Dealer","filter":["XInCost"]}},"op":"Ge","right":1}},"effects":[{"Draw":{}}]}}]}}"#, &["Ability.Spell", "Amount.CountOf", "Effect.DelayedTrigger", "Effect.Draw", "Trigger.Did"])]
    #[case::equip_pays_a_mana_cost(r#"{"Keyword":{"Equip":"{2}"}}"#, &["Cost.Mana", "Keyword.Equip"])]
    #[case::reconfigure_pays_a_mana_cost(r#"{"Keyword":{"Reconfigure":"{2}"}}"#, &["Cost.Mana", "Keyword.Reconfigure"])]
    #[case::unattaching_the_source_only_while_it_is_attached(r#"{"Activated":{"cost":"{2}","timing":"Sorcery","condition":{"Compare":{"left":{"Count":[{"Is":"Attached"},{"Type":"Creature"}]},"op":"Ge","right":1}},"effects":[{"Unattach":{"what":"This"}}]}}"#, &["Ability.Activated", "Ability.Condition", "Ability.Sorcery", "Cost.Mana", "Effect.Unattach"])]
    #[case::an_aura_that_enchants_a_creature(r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}}"#, &["Keyword.Enchant"])]
    #[case::an_aura_that_enchants_a_card_in_a_graveyard(r#"{"Keyword":{"Enchant":[{"Type":"Creature"},{"In":"Graveyard"}]}}"#, &["Keyword.Enchant", "Keyword.Enchant.Graveyard"])]
    #[case::an_aura_that_enchants_a_card_in_exile(r#"{"Keyword":{"Enchant":[{"Type":"Creature"},{"In":"Exile"}]}}"#, &["Keyword.Enchant", "Keyword.Enchant.Elsewhere"])]
    #[case::life_for_two_named_players(r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"GainLife":{"who":{"Union":["You",{"Target":0}]},"amount":2}}]}}"#, &["Ability.Spell", "Effect.GainLife"])]
    #[case::mana_of_the_colored_symbols(r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"AddMana":{"mana":{"ClpColoredCostOf":{"Target":0}}}}]}}"#, &["Ability.Spell", "Effect.AddMana", "Effect.AddMana.ClpColoredCostOf"])]
    #[case::mana_of_the_milled_card(r#"{"Activated":{"cost":[{"Mill":1}],"effects":[{"AddMana":{"mana":{"ClpColoredCostOf":"Paid"}}}]}}"#, &["Ability.Activated", "Cost.Mill", "Effect.AddMana", "Effect.AddMana.ClpColoredCostOf"])]
    #[case::a_treasure_like_mana_ability(r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#, &["Ability.Activated", "Cost.SacrificeSelf", "Cost.Tap", "Effect.AddMana"])]
    #[case::sol_ring(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]}}}]}}"#, &["Ability.Activated", "Ability.ManaAbility.Complex", "Cost.Tap", "Effect.AddMana"])]
    #[case::mana_for_creature_spells_only(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1},"only":[{"Spell":{"types":["Creature"]}}]}}]}}"#, &["Ability.Activated", "Cost.Tap", "Effect.AddMana", "Effect.AddMana.Restricted"])]
    #[case::a_cost_increase(r#"{"CostModifier":{"applies_to":["Spell",{"Not":{"Type":"Creature"}}],"change":"Increase","mana":"{1}"}}"#, &["Ability.CostModifier"])]
    #[case::a_cost_reduction_for_each_creature(r#"{"CostModifier":{"applies_to":["Spell",{"ControlledBy":"You"}],"change":"Reduce","mana":"{1}","per":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#, &["Ability.CostModifier"])]
    #[case::a_condition_on_a_cost_modifier(r#"{"CostModifier":{"applies_to":["Spell"],"change":"Reduce","mana":"{1}","condition":"YourTurn"}}"#, &["Ability.CostModifier"])]
    fn how_often_from_where_and_by_what_chance_an_ability_works_counts_as_a_primitive(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(problems(json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(json).unwrap();
        let expected: BTreeSet<String> = expected.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(used_primitives(&ability), expected);
    }

    #[rstest]
    #[case::r115_flashback(r#"{"Keyword":{"Flashback":[{"Mana":"{3}{R}"},{"RemoveCountersAmong":{"counter":"loyalty","count":"X","from":[{"Type":"Planeswalker"},{"ControlledBy":"You"}]}},{"XAtLeast":1}]}}"#, true)]
    #[case::r115_escape(r#"{"Keyword":{"Escape":[{"Mana":"{1}{R}"},{"XAtLeast":1}]}}"#, true)]
    #[case::r115_an_additional_cost(
        r#"{"AdditionalCost":{"cost":[{"XAtLeast":1}],"required":true}}"#,
        false
    )]
    fn r115_a_least_x_of_a_way_is_read_there(#[case] json: &str, #[case] way: bool) {
        let ability: Ability = serde_json::from_str(json).unwrap();
        let used = used_primitives(&ability);
        assert_eq!(used.contains("Cost.XAtLeast.Way"), way, "{used:?}");
        assert_eq!(
            used.contains("Cost.XAtLeast.Elsewhere") || used.contains("Cost.XAtLeast.Spell"),
            !way,
            "{used:?}"
        );
    }

    const ALL_MINE: &str = r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#;

    #[rstest]
    #[case::an_anthem(ALL_MINE, r#"{"ModifyPT":{"power":1,"toughness":1}}"#, &["Mod.ModifyPT"])]
    #[case::set_power_and_toughness(ALL_MINE, r#"{"SetPT":{"power":1,"toughness":1}}"#, &["Mod.SetPT"])]
    #[case::switching_them(r#""This""#, r#""SwitchPT""#, &["Mod.SwitchPT"])]
    #[case::a_type(ALL_MINE, r#"{"AddType":"Artifact"}"#, &["Mod.AddType"])]
    #[case::a_type_removed(ALL_MINE, r#"{"RemoveType":"Creature"}"#, &["Mod.RemoveType"])]
    #[case::a_subtype(ALL_MINE, r#"{"AddSubtype":"Elf"}"#, &["Mod.AddSubtype"])]
    #[case::colours(ALL_MINE, r#"{"SetColors":["Blue"]}"#, &["Mod.SetColors"])]
    #[case::a_keyword(ALL_MINE, r#"{"AddKeyword":"Flying"}"#, &["Keyword.Flying", "Mod.AddKeyword"])]
    #[case::a_keyword_taken_away(ALL_MINE, r#"{"RemoveKeyword":"Flying"}"#, &["Keyword.Flying", "Mod.RemoveKeyword"])]
    #[case::protection(ALL_MINE, r#"{"AddKeyword":{"Protection":[{"Color":"Red"}]}}"#, &["Keyword.Protection", "Mod.AddKeyword"])]
    #[case::shroud(ALL_MINE, r#"{"AddKeyword":"Shroud"}"#, &["Keyword.Shroud", "Mod.AddKeyword"])]
    #[case::hexproof_for_you(r#""You""#, r#"{"AddKeyword":"Hexproof"}"#, &["Keyword.Hexproof", "Mod.AddKeyword"])]
    #[case::shroud_for_each_player(r#""EachPlayer""#, r#"{"AddKeyword":"Shroud"}"#, &["Keyword.Shroud", "Mod.AddKeyword"])]
    #[case::protection_for_opponents(r#""Opponents""#, r#"{"AddKeyword":{"Protection":[{"Color":"Red"}]}}"#, &["Keyword.Protection", "Mod.AddKeyword"])]
    #[case::hexproof_taken_from_the_enchanted_player(r#""AttachedPlayer""#, r#"{"RemoveKeyword":"Hexproof"}"#, &["Keyword.Hexproof", "Mod.RemoveKeyword"])]
    #[case::every_ability_lost(ALL_MINE, r#""LoseAbilities""#, &["Mod.LoseAbilities"])]
    #[case::control_of_the_enchanted_creature(r#""Attached""#, r#"{"SetController":"You"}"#, &["Mod.SetController"])]
    #[case::not_attacking(ALL_MINE, r#""CantAttack""#, &["Mod.CantAttack"])]
    #[case::not_blocking(r#""This""#, r#""CantBlock""#, &["Mod.CantBlock"])]
    #[case::an_activated_ability(
        ALL_MINE,
        r#"{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}"#,
        &["Ability.Activated", "Cost.Tap", "Effect.Draw", "Mod.GrantAbility"]
    )]
    #[case::a_triggered_ability_with_a_target(
        ALL_MINE,
        r#"{"GrantAbility":{"Triggered":{"when":{"Attacks":{"what":[{"This":null}]}},"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":1}}]}}}"#,
        &["Ability.Triggered", "Effect.DealDamage", "Mod.GrantAbility", "Trigger.Attacks"]
    )]
    #[case::a_static_ability(
        ALL_MINE,
        r#"{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}}"#,
        &["Mod.GrantAbility", "Mod.ModifyPT"]
    )]
    fn a_static_ability_names_the_modifications_it_uses(
        #[case] affected: &str,
        #[case] modification: &str,
        #[case] names: &[&str],
    ) {
        let json = format!(r#"{{"Static":{{"affected":{affected},"mods":[{modification}]}}}}"#);
        assert_eq!(problems(&json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(&json).unwrap();
        let expected: BTreeSet<String> = ["Ability.Static"]
            .iter()
            .chain(names)
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(used_primitives(&ability), expected);
    }

    #[rstest]
    #[case::a_spell_is_not_granted(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Spell":{"effects":[{"Draw":{}}]}}}]}}"#,
        "abilities[0].Static.mods[0]: only an activated, a triggered, a static, a rule, a replacement or a cost-modifying ability can be granted"
    )]
    #[case::a_keyword_is_not_granted_this_way(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Keyword":"Flying"}}]}}"#,
        "abilities[0].Static.mods[0]: only an activated, a triggered, a static, a rule, a replacement or a cost-modifying ability can be granted"
    )]
    #[case::a_granted_static_cannot_grant_in_turn(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}]}}}]}}"#,
        "a static ability that is granted cannot grant abilities in turn"
    )]
    #[case::r109_an_equipment_enters_attached_only_as_itself_enters(
        r#"{"Replacement":{"when":{"Enters":{"what":[{"Type":"Creature"}]}},"by":{"R109EntersAttached":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#,
        "only the Equipment itself enters attached"
    )]
    #[case::r109_entering_attached_is_no_turning_up(
        r#"{"Replacement":{"when":{"TurnedFaceUp":{"what":["This"]}},"by":{"R109EntersAttached":[{"Type":"Creature"}]}}}"#,
        "only the Equipment itself enters attached"
    )]
    #[case::a_granted_static_is_not_characteristic_defining(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"SetColors":["Blue"]}],"defining":true}}}]}}"#,
        "a static ability that is granted cannot be characteristic-defining"
    )]
    #[case::a_granted_ability_has_a_scope_of_its_own(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{"who":{"Target":0}}}]}}}]}}"#,
        "mods[0].GrantAbility.Activated.effects[0].Draw.who: target 0 does not exist"
    )]
    #[case::a_colour_is_chosen_as_an_effect_begins(
        r#"{"Static":{"affected":"This","mods":["AddProtectionFromChosenColor"]}}"#,
        "a colour or card type is chosen as an effect begins, so only a `Continuous` effect adds protection from it"
    )]
    #[case::this_ability_goes_with_a_copy_only(
        r#"{"Static":{"affected":"This","mods":["ThisAbility"]}}"#,
        "a loyalty or this ability changes only the copiable values of a copy (`except`)"
    )]
    #[case::a_player_takes_only_the_keywords_players_have(
        r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Flying"}]}}"#,
        "abilities[0].Static.affected: expected an object but this is a player"
    )]
    #[case::a_player_takes_keywords_alone(
        r#"{"Static":{"affected":"You","mods":[{"AddKeyword":"Hexproof"},{"AddType":"Artifact"}]}}"#,
        "abilities[0].Static.affected: expected an object but this is a player"
    )]
    #[case::a_player_is_not_an_affected_object(
        r#"{"Static":{"affected":"You","mods":[{"AddType":"Artifact"}]}}"#,
        "abilities[0].Static.affected: expected an object but this is a player"
    )]
    #[case::a_target_is_not_chosen_by_a_static(
        r#"{"Static":{"affected":{"Target":0},"mods":[{"AddType":"Artifact"}]}}"#,
        "abilities[0].Static.affected: target 0 does not exist"
    )]
    #[case::a_static_changes_something(
        r#"{"Static":{"affected":"This","mods":[]}}"#,
        "abilities[0].Static.mods: needs at least one modification"
    )]
    #[case::control_goes_to_a_player(
        r#"{"Static":{"affected":"This","mods":[{"SetController":"This"}]}}"#,
        "abilities[0].Static.mods[0]: expected a player but this is an object"
    )]
    fn a_bad_static_ability_is_named_where_it_is_wrong(#[case] json: &str, #[case] message: &str) {
        let found = problems(json);
        assert!(
            found.iter().any(|problem| problem.contains(message)),
            "{message:?} is not among {found:#?}"
        );
    }

    #[rstest]
    #[case::loyalty_on_a_target_opponent(
        r#"{"Loyalty":{"cost":{"Plus":1},"targets":[{"what":"Opponent"}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"loyalty","count":{"Count":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]}}}]}}"#,
        Some("PutCounters.on: expected an object but this is a player")
    )]
    #[case::plus_one_on_you(
        r#"{"Spell":{"effects":[{"PutCounters":{"on":"You","counter":"+1/+1"}}]}}"#,
        Some("PutCounters.on: expected an object but this is a player")
    )]
    #[case::hone_on_each_opponent(
        r#"{"Spell":{"effects":[{"PutCounters":{"on":"Opponents","counter":{"Other":"hone"}}}]}}"#,
        Some("PutCounters.on: expected an object but this is a player")
    )]
    #[case::energy_on_a_card(
        r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"energy"},"count":2}}]}}"#,
        Some("PutCounters.on: expected a player but this is an object")
    )]
    #[case::loyalty_on_the_card(
        r#"{"Loyalty":{"cost":{"Plus":1},"targets":[{"what":"Opponent"}],"effects":[{"PutCounters":{"on":"This","counter":"loyalty","count":{"Count":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]}}}]}}"#,
        None
    )]
    #[case::poison_on_a_target_player(
        r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"poison"}}]}}"#,
        None
    )]
    #[case::energy_experience_rad_and_tickets_on_you(
        r#"{"Spell":{"effects":[{"PutCounters":{"on":"You","counter":{"Other":"energy"}}},{"PutCounters":{"on":"You","counter":{"Other":"experience"}}},{"PutCounters":{"on":"You","counter":{"Other":"rad"}}},{"PutCounters":{"on":"You","counter":{"Other":"ticket"}}}]}}"#,
        None
    )]
    #[case::a_plus_one_on_any_target(
        r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}]}}"#,
        None
    )]
    fn a_counter_goes_on_what_can_hold_its_kind(#[case] json: &str, #[case] message: Option<&str>) {
        let found = problems(json);
        let holder: Vec<&String> = found
            .iter()
            .filter(|problem| problem.contains("PutCounters.on"))
            .collect();
        match message {
            Some(message) => assert!(
                holder.iter().any(|problem| problem.contains(message)),
                "{message:?} is not among {found:#?}"
            ),
            None => assert!(holder.is_empty(), "{found:#?}"),
        }
    }

    #[rstest]
    #[case::a_loyalty_ability(
        r#"{"Static":{"affected":{"Each":[{"Type":"Planeswalker"}]},"mods":[{"GrantAbility":{"Loyalty":{"cost":"Zero","effects":[{"Proliferate":{}}]}}}]}}"#
    )]
    #[case::an_activated_ability(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}]}}"#
    )]
    fn ep22_an_activated_or_loyalty_ability_is_granted(#[case] json: &str) {
        let found = problems(json);
        assert!(found.is_empty(), "{found:#?}");
    }

    #[rstest]
    #[case::must_attack(r#"{"MustAttack":"This"}"#, "MustAttack")]
    #[case::must_block(r#"{"MustBlock":{"Each":[{"Type":"Creature"}]}}"#, "MustBlock")]
    #[case::provoke(
        r#"{"MustBlockAttacker":{"who":"This","attacker":"This"}}"#,
        "MustBlockAttacker"
    )]
    #[case::combat(r#"{"Combat":{"who":"This","quirk":"CantBlockAlone"}}"#, "Combat")]
    #[case::a_keyword_kept_from_triggering(
        r#"{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":{"ClpTriggerOfKeyword":"Ward"}}}"#,
        "Cant.ClpTriggerOfKeyword"
    )]
    #[case::hexproof_ignored(
        r#"{"IgnoreHexproof":{"by":"You","players":"Opponents"}}"#,
        "IgnoreHexproof"
    )]
    #[case::not_countered(
        r#"{"CantBeCountered":{"Each":["Spell",{"ControlledBy":"You"}]}}"#,
        "CantBeCountered"
    )]
    #[case::no_life_gain(r#"{"CantGainLife":"EachPlayer"}"#, "CantGainLife")]
    #[case::no_life_loss_from_damage(r#"{"NoLifeLossFromDamage":"You"}"#, "NoLifeLossFromDamage")]
    #[case::radiation_gains_life(r#"{"RadiationGainsLife":"You"}"#, "RadiationGainsLife")]
    #[case::no_draw(r#"{"CantDraw":"Opponents"}"#, "CantDraw")]
    #[case::no_search(r#"{"CantSearch":"You"}"#, "CantSearch")]
    #[case::a_revealed_top(r#"{"RevealTop":"You"}"#, "RevealTop")]
    #[case::triggers_again(
        r#"{"TriggerAgain":{"cause":{"ZoneChange":{"what":[{"Type":"Creature"}],"to":"Battlefield"}}}}"#,
        "TriggerAgain"
    )]
    fn a_rule_names_itself_and_the_patterns_it_uses_as_a_static_ability_and_as_an_effect(
        #[case] rule: &str,
        #[case] name: &str,
    ) {
        let pattern = rule.contains("TriggerAgain");
        for (json, head) in [
            (format!(r#"{{"Rule":{{"rule":{rule}}}}}"#), "Ability.Rule"),
            (
                format!(
                    r#"{{"Spell":{{"effects":[{{"Rule":{{"rule":{rule},"duration":"UntilEndOfTurn"}}}}]}}}}"#
                ),
                "Effect.Rule",
            ),
        ] {
            assert_eq!(problems(&json), Vec::<String>::new(), "{json}");
            let ability: Ability = serde_json::from_str(&json).unwrap();
            let mut expected: BTreeSet<String> = [head, &format!("Rule.{name}")]
                .iter()
                .map(|name| (*name).to_owned())
                .collect();
            if head == "Effect.Rule" {
                expected.insert("Ability.Spell".to_owned());
            }
            if let Some((rule, _)) = name.split_once('.') {
                expected.insert(format!("Rule.{rule}"));
            }
            if pattern {
                expected.insert("Trigger.ZoneChange".to_owned());
            }
            if name.starts_with("Cant.") {
                expected.insert("Rule.Cant".to_owned());
            }
            assert_eq!(used_primitives(&ability), expected, "{json}");
        }
    }

    #[rstest]
    #[case::life_of_an_object(
        r#"{"Rule":{"rule":{"CantGainLife":"This"}}}"#,
        "abilities[0].Rule.rule.CantGainLife: expected a player but this is an object"
    )]
    #[case::attack_of_a_player(
        r#"{"Rule":{"rule":{"MustAttack":"You"}}}"#,
        "abilities[0].Rule.rule.MustAttack: expected an object but this is a player"
    )]
    #[case::a_target_in_a_static_rule(
        r#"{"Rule":{"rule":{"MustAttack":{"Target":0}}}}"#,
        "abilities[0].Rule.rule.MustAttack: target 0 does not exist"
    )]
    #[case::a_target_in_the_cause(
        r#"{"Rule":{"rule":{"TriggerAgain":{"cause":{"ZoneChange":{"what":[{"Is":{"Target":0}}]}}}}}}"#,
        "abilities[0].Rule.rule.TriggerAgain.cause.what[0]: target 0 does not exist"
    )]
    #[case::an_inverted_random_range(
        r#"{"Spell":{"effects":[{"Draw":{"count":{"Random":{"min":3,"max":1}}}}]}}"#,
        "the minimum 3 is above the maximum 1"
    )]
    #[case::a_bad_target_in_a_when_branch(
        r#"{"Spell":{"effects":[{"Draw":{"count":{"When":{"condition":{"Compare":{"left":1,"op":"Eq","right":1}},"then":{"TargetCount":4},"otherwise":1}}}}]}}"#,
        "Draw.count.then: target 4 does not exist"
    )]
    #[case::a_bad_target_in_a_when_condition(
        r#"{"Spell":{"effects":[{"Draw":{"count":{"When":{"condition":{"Compare":{"left":{"TargetCount":2},"op":"Eq","right":1}},"then":1,"otherwise":1}}}}]}}"#,
        "Draw.count.condition.left: target 2 does not exist"
    )]
    #[case::the_triggering_event_in_the_cause(
        r#"{"Rule":{"rule":{"TriggerAgain":{"cause":{"ZoneChange":{"what":[{"Is":"Triggering"}]}}}}}}"#,
        "`Triggering` is only valid in a triggered ability"
    )]
    #[case::a_player_word_as_a_subtype(
        r#"{"Static":{"affected":{"Each":[{"Subtype":"You"}]},"mods":[{"AddKeyword":"Hexproof"}]}}"#,
        "`You` is not a subtype"
    )]
    #[case::a_selector_word_as_a_subtype(
        r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Subtype":"Opponent"}]}}}]}}"#,
        "`Opponent` is not a subtype"
    )]
    #[case::a_spell_word_as_an_added_subtype(
        r#"{"Static":{"affected":"This","mods":[{"AddSubtype":"Spell"}]}}"#,
        "`Spell` is not a subtype"
    )]
    #[case::r5511_affected_outside_an_entering_count(
        r#"{"Replacement":{"when":{"Destroyed":{"what":["This"]}},"by":"Regenerate","condition":{"Compare":{"left":{"Stat":{"of":"Affected","stat":"Power"}},"op":"Ge","right":1}}}}"#,
        "`Affected` is only valid in the changes of a static ability"
    )]
    #[case::affected_outside_a_static_ability(
        r#"{"Spell":{"effects":[{"Draw":{"count":{"Counters":{"on":"Affected","counter":"charge"}}}}]}}"#,
        "`Affected` is only valid in the changes of a static ability"
    )]
    #[case::tapping_from_the_graveyard(
        r#"{"Activated":{"cost":["Tap"],"from":"Graveyard","effects":[{"Draw":{}}]}}"#,
        "abilities[0].Activated.from: `Tap` is paid from the battlefield"
    )]
    #[case::sacrificing_the_source_from_a_hand(
        r#"{"Activated":{"cost":["SacrificeSelf"],"from":"Hand","effects":[{"Draw":{}}]}}"#,
        "abilities[0].Activated.from: `SacrificeSelf` is paid from the battlefield"
    )]
    #[case::discarding_the_source_from_the_battlefield(
        r#"{"Activated":{"cost":["DiscardSelf"],"effects":[{"Draw":{}}]}}"#,
        "abilities[0].Activated.from: `DiscardSelf` is paid from a hand"
    )]
    #[case::activated_from_the_library(
        r#"{"Activated":{"cost":"{1}","from":"Library","effects":[{"Draw":{}}]}}"#,
        "abilities[0].Activated.from: an activated ability works from the battlefield, a hand"
    )]
    #[case::tapping_from_the_stack(
        r#"{"Activated":{"cost":["Tap"],"from":"Stack","effects":[{"Draw":{}}]}}"#,
        "abilities[0].Activated.from: `Tap` is paid from the battlefield"
    )]
    #[case::a_state_among_events(
        r#"{"Triggered":{"when":{"AnyOf":[{"Attacks":{"what":["This"]}},{"State":{"condition":"YourTurn"}}]},"effects":[{"Draw":{}}]}}"#,
        "abilities[0].Triggered.when[1]: a state is the whole pattern of a triggered ability"
    )]
    #[case::what_the_event_went_against_outside_a_trigger(
        r#"{"Spell":{"effects":[{"Draw":{"who":"Against"}}]}}"#,
        "`Against` is only valid in a triggered ability"
    )]
    #[case::a_state_in_a_delayed_trigger(
        r#"{"Spell":{"effects":[{"DelayedTrigger":{"when":{"State":{"condition":"YourTurn"}},"effects":[{"Draw":{}}]}}]}}"#,
        "a state is the whole pattern of a triggered ability"
    )]
    #[case::ep27_a_loss_prevented(
        r#"{"Replacement":{"when":{"LoseGame":{}},"by":"Prevent"}}"#,
        "a loss of the game is replaced only by steps that happen instead"
    )]
    #[case::ep27_tokens_lessened(
        r#"{"Replacement":{"when":{"TokenCreation":{"controller":"You"}},"by":{"Subtract":1}}}"#,
        "only damage or counters are lessened"
    )]
    #[case::ep27_damage_capped_at_nothing(
        r#"{"Replacement":{"when":{"Damage":{}},"by":{"Cap":0}}}"#,
        "capping damage at 0 is `Prevent`"
    )]
    #[case::ep27_draws_halved(
        r#"{"Replacement":{"when":{"Draw":{"who":"You"}},"by":"Half"}}"#,
        "only the counters or the damage of an event are halved"
    )]
    #[case::ep27_life_only_and_opponents_cant_win(
        r#"{"Rule":{"rule":{"CantLoseGame":{"who":"You","opponents_cant_win":true,"life_only":true}}}}"#,
        "a rule that spares only the loss for life lets the opponents win as usual"
    )]
    #[case::a_state_in_the_cause_of_a_rule(
        r#"{"Rule":{"rule":{"TriggerAgain":{"cause":{"State":{"condition":"YourTurn"}}}}}}"#,
        "a state is the whole pattern of a triggered ability"
    )]
    #[case::the_triggering_event_in_a_state(
        r#"{"Triggered":{"when":{"State":{"condition":{"Matches":{"subject":"Triggering","selector":[]}}}},"effects":[{"Draw":{}}]}}"#,
        "`Triggering` is only valid in a triggered ability"
    )]
    #[case::the_triggering_event_in_what_a_state_does(
        r#"{"Triggered":{"when":{"State":{"condition":"YourTurn"}},"effects":[{"Draw":{"who":"Triggering"}}]}}"#,
        "`Triggering` is only valid in a triggered ability"
    )]
    #[case::a_static_ability_from_the_graveyard_that_affects_itself(
        r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Haste"}],"from":"Graveyard"}}"#,
        "abilities[0].Static.affected: a static ability that works from another zone affects the objects a selector names"
    )]
    #[case::from_a_hand(
        r#"{"Rule":{"rule":{"CantDraw":"You"},"from":"Hand"}}"#,
        "abilities[0].Rule.from: a rule works from the battlefield"
    )]
    #[case::a_permission_from_a_hand_without_flash(
        r#"{"Rule":{"rule":{"MayCast":{"what":["This"]}},"from":"Hand"}}"#,
        "abilities[0].Rule.from: a rule works from the battlefield"
    )]
    #[case::a_flash_permission_from_a_hand_for_other_cards(
        r#"{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"}],"flash":true}},"from":"Hand"}}"#,
        "abilities[0].Rule.from: a rule works from the battlefield"
    )]
    #[case::from_the_stack_for_another_rule(
        r#"{"Rule":{"rule":{"CantDraw":"You"},"from":"Stack"}}"#,
        "abilities[0].Rule.from: a rule works from the battlefield"
    )]
    #[case::from_the_stack_for_another_spell(
        r#"{"Rule":{"rule":{"CantBeCountered":{"Each":["Spell"]}},"from":"Stack"}}"#,
        "abilities[0].Rule.from: a rule works from the battlefield"
    )]
    #[case::the_entered_type_in_an_effect(
        r#"{"Spell":{"effects":[{"Continuous":{"affected":"This","mods":["AddChosenSubtype"],"duration":"UntilEndOfTurn"}}]}}"#,
        "the choice the source made as it entered is read by its static ability only"
    )]
    #[case::the_entered_colour_in_an_effect(
        r#"{"Spell":{"effects":[{"Continuous":{"affected":"This","mods":["SetChosenColor"],"duration":"UntilEndOfTurn"}}]}}"#,
        "the choice the source made as it entered is read by its static ability only"
    )]
    #[case::a_granted_rule_works_from_the_battlefield(
        r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Rule":{"rule":{"CantBeCountered":"This"},"from":"Stack"}}}]}}"#,
        "a granted rule or replacement works from the battlefield"
    )]
    fn a_bad_rule_zone_cost_or_state_is_named_where_it_is_wrong(
        #[case] json: &str,
        #[case] message: &str,
    ) {
        let found = problems(json);
        assert!(
            found.iter().any(|problem| problem.contains(message)),
            "{message:?} is not among {found:#?}"
        );
    }

    #[test]
    fn this_spell_cant_be_countered_works_from_the_stack_and_names_no_zone_gap() {
        let json = r#"{"Rule":{"rule":{"CantBeCountered":"This"},"from":"Stack"}}"#;
        assert_eq!(problems(json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(json).unwrap();
        let expected: BTreeSet<String> = ["Ability.Rule", "Rule.CantBeCountered"]
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(used_primitives(&ability), expected, "no `Ability.From`");
    }

    #[rstest]
    #[case::improvise(r#""Improvise""#, true)]
    #[case::convoke(r#""Convoke""#, true)]
    #[case::delve(r#""Delve""#, true)]
    #[case::flying(r#""Flying""#, false)]
    #[case::cascade(r#""Cascade""#, false)]
    fn a_static_ability_over_spells_gives_only_the_keywords_that_help_pay(
        #[case] keyword: &str,
        #[case] allowed: bool,
    ) {
        let json = format!(
            r#"{{"Static":{{"affected":{{"Each":["Spell",{{"ControlledBy":"You"}}]}},"mods":[{{"AddKeyword":{keyword}}}]}}}}"#
        );
        assert_eq!(problems(&json).is_empty(), allowed, "{keyword}");
        let ability: Ability = serde_json::from_str(&json).unwrap();
        assert!(used_primitives(&ability).contains("Ability.Static.SpellKeywords"));
    }

    const SWAMPS: &str = r#"{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]}"#;

    #[rstest]
    #[case::power_and_toughness_from_a_count(
        format!(r#"{{"SetPT":{{"power":{SWAMPS},"toughness":{SWAMPS}}}}}"#),
        &["Mod.SetPT"]
    )]
    #[case::colours(r#"{"SetColors":["Blue","Red"]}"#.to_owned(), &["Mod.SetColors"])]
    #[case::a_type(r#"{"AddType":"Artifact"}"#.to_owned(), &["Mod.AddType"])]
    #[case::a_subtype(r#"{"AddSubtype":"Elf"}"#.to_owned(), &["Mod.AddSubtype"])]
    fn a_characteristic_defining_ability_names_that_it_defines(
        #[case] modification: String,
        #[case] names: &[&str],
    ) {
        let json = format!(
            r#"{{"Static":{{"affected":"This","mods":[{modification}],"defining":true}}}}"#
        );
        assert_eq!(problems(&json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(&json).unwrap();
        let expected: BTreeSet<String> = ["Ability.Static", "Ability.Static.Defining"]
            .iter()
            .chain(names)
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(used_primitives(&ability), expected);
        // The flag is part of the data and stays off when it is not set.
        let plain = json.replace(r#","defining":true"#, "");
        assert!(
            !used_primitives(&serde_json::from_str(&plain).unwrap())
                .contains("Ability.Static.Defining")
        );
        assert_eq!(serde_json::to_string(&ability).unwrap(), json);
    }

    #[rstest]
    #[case::only_its_own_object(
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"SetColors":["Blue"]}],"defining":true}}"#,
        "abilities[0].Static.affected: a characteristic-defining ability affects only its own object"
    )]
    #[case::no_condition(
        r#"{"Static":{"affected":"This","mods":[{"SetColors":["Blue"]}],"condition":"YourTurn","defining":true}}"#,
        "abilities[0].Static.condition: a characteristic-defining ability has no condition"
    )]
    #[case::every_zone(
        r#"{"Static":{"affected":"This","mods":[{"SetColors":["Blue"]}],"defining":true,"from":"Graveyard"}}"#,
        "abilities[0].Static.from: a characteristic-defining ability works in every zone"
    )]
    #[case::not_a_pump(
        r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}}],"defining":true}}"#,
        "abilities[0].Static.mods[0]: a characteristic-defining ability only sets"
    )]
    #[case::not_abilities(
        r#"{"Static":{"affected":"This","mods":[{"SetColors":["Blue"]},{"AddKeyword":"Flying"}],"defining":true}}"#,
        "abilities[0].Static.mods[1]: a characteristic-defining ability only sets"
    )]
    fn a_characteristic_defining_ability_that_defines_more_than_its_own_characteristics_is_refused(
        #[case] json: &str,
        #[case] message: &str,
    ) {
        let found = problems(json);
        assert!(
            found.iter().any(|problem| problem.contains(message)),
            "{message:?} is not among {found:#?}"
        );
    }

    #[test]
    fn a_granted_triggered_ability_leaves_the_scope_of_the_static_as_it_was() {
        // The granted ability is a trigger, where `Triggering` is valid; the condition after it is not.
        let json = r#"{"Static":{"affected":"This","mods":[{"GrantAbility":{"Triggered":{"when":{"Attacks":{"what":[{"This":null}]}},"effects":[{"Draw":{}}]}}}],"condition":{"Matches":{"subject":"Triggering","selector":[]}}}}"#;
        let found = problems(json);
        assert!(
            found
                .iter()
                .any(|p| p.contains("`Triggering` is only valid in a triggered ability")),
            "{found:#?}"
        );
    }

    #[rstest]
    #[case::counters_in_a_condition(
        r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Counters":{"on":"This","counter":"+1/+1"}},"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#,
        &["Ability.Spell", "Effect.Draw", "Effect.If"]
    )]
    #[case::counters_as_an_amount(
        r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Counters":{"on":"This","counter":"+1/+1"}}}}]}}"#,
        &["Ability.Spell", "Effect.DealDamage"]
    )]
    #[case::counters_inside_a_sum_inside_a_negation(
        r#"{"Spell":{"effects":[{"If":{"condition":{"Not":{"Compare":{"left":{"Sum":[1,{"Counters":{"on":"You","counter":"poison"}}]},"op":"Lt","right":3}}},"then":[]}}]}}"#,
        &["Ability.Spell", "Effect.If"]
    )]
    #[case::a_selector_over_counters(
        r#"{"Spell":{"effects":[{"Draw":{"count":{"Count":[{"Type":"Creature"},{"HasCounter":"+1/+1"}]}}}]}}"#,
        &["Ability.Spell", "Effect.Draw"]
    )]
    #[case::putting_counters_on_a_player(
        r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"poison","count":3}}]}}"#,
        &["Ability.Spell", "Effect.PutCounters"]
    )]
    #[case::removing_counters(
        r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"RemoveCounters":{"from":{"Target":0},"counter":"-1/-1"}}]}}"#,
        &["Ability.Spell", "Effect.RemoveCounters"]
    )]
    #[case::moving_counters(
        r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}},{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"MoveCounters":{"from":{"Target":0},"to":{"Target":1},"counter":"+1/+1","count":2}}]}}"#,
        &["Ability.Spell", "Effect.MoveCounters"]
    )]
    fn counters_are_read_like_any_other_value_and_the_effects_that_change_them_are_primitives(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(problems(json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(json).unwrap();
        let expected: BTreeSet<String> = expected.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(used_primitives(&ability), expected);
    }

    #[rstest]
    #[case::removing_counters_from_a_name_nothing_bound(
        r#"{"Spell":{"effects":[{"RemoveCounters":{"from":{"Bound":"nothing"},"counter":"+1/+1"}}]}}"#,
        "`nothing` is not bound by an earlier step"
    )]
    #[case::moving_counters_from_a_player(
        r#"{"Spell":{"effects":[{"MoveCounters":{"from":"You","to":"This","counter":"poison"}}]}}"#,
        "expected an object"
    )]
    #[case::moving_counters_onto_a_player(
        r#"{"Spell":{"effects":[{"MoveCounters":{"from":"This","to":"You","counter":"poison"}}]}}"#,
        "expected an object"
    )]
    #[case::counters_of_a_target_that_does_not_exist(
        r#"{"Spell":{"effects":[{"Draw":{"count":{"Counters":{"on":{"Target":0},"counter":"charge"}}}}]}}"#,
        "target 0 does not exist"
    )]
    fn the_references_of_counter_effects_and_amounts_are_checked(
        #[case] json: &str,
        #[case] message: &str,
    ) {
        let found = problems(json);
        assert!(
            found.iter().any(|problem| problem.contains(message)),
            "{message:?} is not among {found:#?}"
        );
    }

    #[rstest]
    #[case::loyalty_as_a_stat(
        r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Stat":{"of":"This","stat":"Loyalty"}},"op":"Ge","right":1}},"then":[]}}]}}"#,
        &["Ability.Spell", "Effect.If"]
    )]
    #[case::loyalty_in_a_selector(
        r#"{"Spell":{"effects":[{"If":{"condition":{"Matches":{"subject":"This","selector":[{"Compare":{"stat":"Loyalty","op":"Ge","to":3}}]}},"then":[]}}]}}"#,
        &["Ability.Spell", "Effect.If"]
    )]
    #[case::a_loyalty_ability(
        r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"Draw":{}}]}}"#,
        &["Ability.Loyalty", "Effect.Draw"]
    )]
    #[case::a_loyalty_ability_that_reads_loyalty(
        r#"{"Loyalty":{"cost":{"Minus":3},"effects":[{"GainLife":{"amount":{"Stat":{"of":"This","stat":"Loyalty"}}}}]}}"#,
        &["Ability.Loyalty", "Effect.GainLife"]
    )]
    #[case::a_loyalty_ability_that_removes_x_counters_waits_for_x(
        r#"{"Loyalty":{"cost":"MinusX","targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"X"}}]}}"#,
        &["Ability.Loyalty", "Cost.Loyalty.X", "Effect.DealDamage"]
    )]
    #[case::power_and_mana_value_are_read(
        r#"{"Spell":{"effects":[{"If":{"condition":{"All":[{"Compare":{"left":{"Stat":{"of":"This","stat":"Power"}},"op":"Ge","right":3}},{"Matches":{"subject":"This","selector":[{"Compare":{"stat":"ManaValue","op":"Le","to":2}}]}}]},"then":[]}}]}}"#,
        &["Ability.Spell", "Effect.If"]
    )]
    #[case::a_divided_amount_of_life(
        r#"{"Spell":{"targets":[{"what":"Player","bounds":{"min":1,"max":2},"divide":2}],"effects":[{"GainLife":{"who":{"Target":0},"amount":"Divided"}}]}}"#,
        &["Ability.Spell", "Amount.Divided.Elsewhere", "Effect.GainLife"]
    )]
    #[case::an_even_share_of_cards(
        r#"{"Spell":{"targets":[{"what":"Player","bounds":{"min":1,"max":null}}],"effects":[{"Draw":{"who":{"Target":0},"count":{"EvenShare":3}}}]}}"#,
        &["Ability.Spell", "Amount.EvenShare.Elsewhere", "Effect.Draw"]
    )]
    #[case::a_divided_amount_read_by_a_selector_of_the_damage(
        r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":1,"max":2},"divide":2}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Count":[{"Compare":{"stat":"Power","op":"Ge","to":"Divided"}}]}}}]}}"#,
        &["Ability.Spell", "Amount.Divided.Elsewhere", "Effect.DealDamage"]
    )]
    fn a_value_the_engine_cannot_read_yet_counts_as_a_primitive(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(problems(json), Vec::<String>::new());
        let ability: Ability = serde_json::from_str(json).unwrap();
        let expected: BTreeSet<String> = expected.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(used_primitives(&ability), expected);
    }

    #[rstest]
    #[case::divided_damage(
        r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":1,"max":2},"divide":2}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"Divided"}}]}}"#,
        &["Ability.Spell", "Effect.DealDamage"]
    )]
    #[case::damage_divided_evenly(
        r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":1,"max":null}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"EvenShare":"X"}}}]}}"#,
        &["Ability.Spell", "Effect.DealDamage"]
    )]
    #[case::divided_counters(
        r#"{"Spell":{"targets":[{"what":{"Object":[]},"bounds":{"min":1,"max":3},"divide":3}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":"Divided"}}]}}"#,
        &["Ability.Spell", "Effect.PutCounters"]
    )]
    #[case::a_share_in_a_sum(
        r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":1,"max":2},"divide":2}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Sum":["Divided",1]}}}]}}"#,
        &["Ability.Spell", "Effect.DealDamage"]
    )]
    fn a_divided_amount_of_damage_or_counters_is_no_primitive_of_its_own(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        let ability: Ability = serde_json::from_str(json).unwrap();
        let expected: BTreeSet<String> = expected.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(used_primitives(&ability), expected);
    }

    #[rstest]
    #[case::being_kicked(
        r#"{"Spell":{"effects":[{"If":{"condition":"Kicked","then":[{"Draw":{}}]}}]}}"#,
        &["Ability.Spell", "Condition.Kicked", "Effect.Draw", "Effect.If"]
    )]
    #[case::being_kicked_with_one_cost(
        r#"{"Spell":{"effects":[{"If":{"condition":{"KickedWith":"{W}"},"then":[{"Draw":{}}]}}]}}"#,
        &["Ability.Spell", "Condition.KickedWith", "Effect.Draw", "Effect.If"]
    )]
    #[case::the_number_of_kicks(
        r#"{"Spell":{"effects":[{"Draw":{"count":"Kicks"}}]}}"#,
        &["Ability.Spell", "Amount.Kicks", "Effect.Draw"]
    )]
    fn being_kicked_counts_as_a_primitive_beside_the_keyword(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        let ability: Ability = serde_json::from_str(json).unwrap();
        let expected: BTreeSet<String> = expected.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(used_primitives(&ability), expected);
    }

    #[rstest]
    #[case::target_out_of_range(
        r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Target":0},"amount":1}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].DealDamage.to: target 0 does not exist"
    )]
    #[case::indices_attach_to_the_name(
        r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"ControlledBy":{"Target":0}}]}}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Destroy.what[0]: target 0 does not exist"
    )]
    #[case::target_unused(
        r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Draw":{}}]}}"#,
        "faces[0].abilities[0].Spell.targets[0]: target 0 is never used"
    )]
    #[case::reflexive_target_out_of_range(
        r#"{"Spell":{"effects":[{"Reflexive":{"effects":[{"LoseLife":{"who":{"Target":0},"amount":1}}]}}]}}"#,
        "Reflexive.effects[0].LoseLife.who: target 0 does not exist"
    )]
    #[case::reflexive_target_unused(
        r#"{"Spell":{"effects":[{"Reflexive":{"targets":[{"what":"Player"}],"effects":[{"Draw":{}}]}}]}}"#,
        "Reflexive.targets[0]: target 0 is never used"
    )]
    #[case::unbound(
        r#"{"Spell":{"effects":[{"Move":{"what":{"Bound":"ghost"},"to":"Hand"}}]}}"#,
        "`ghost` is not bound by an earlier step"
    )]
    #[case::bound_in_a_branch_is_not_visible_after(
        r#"{"Spell":{"effects":[{"May":{"effects":[{"LookAtTop":{"as":"top"}}]}},{"Reveal":{"what":{"Bound":"top"}}}]}}"#,
        "`top` is not bound by an earlier step"
    )]
    #[case::bound_twice(
        r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"LookAtTop":{"as":"top"}}]}}"#,
        "`top` is already bound"
    )]
    #[case::a_repeat_with_no_passes(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":"YourTurn","effects":[{"Draw":{}}],"most":0}}]}}"#,
        "`most` is between 1 and 1000"
    )]
    #[case::a_repeat_past_the_hard_bound(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":"YourTurn","effects":[{"Draw":{}}],"most":1001}}]}}"#,
        "`most` is between 1 and 1000"
    )]
    #[case::a_repeat_with_no_body(
        r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":"YourTurn","effects":[],"most":2}}]}}"#,
        "a repeat with nothing to do"
    )]
    #[case::piles_bound_twice(
        r#"{"Spell":{"effects":[{"SeparatePiles":{"what":"This","chooser":"Opponents","as":"p","rest_as":"p"}}]}}"#,
        "`p` is already bound"
    )]
    #[case::a_chosen_value_never_chosen(
        r#"{"Spell":{"effects":[{"GainLife":{"amount":{"ChosenAs":"it"}}}]}}"#,
        "`it` is not bound by an earlier step"
    )]
    #[case::a_chosen_value_read_as_a_selector_never_chosen(
        r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"ChosenAs":"it"}]}}}]}}"#,
        "`it` is not bound by an earlier step"
    )]
    #[case::a_value_read_as_an_object(
        r#"{"Spell":{"effects":[{"ChooseValue":{"kind":"Color","as":"it"}},{"Destroy":{"what":{"Bound":"it"}}}]}}"#,
        "expected an object but this is a chosen value"
    )]
    #[case::an_object_read_as_a_chosen_value(
        r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"GainLife":{"amount":{"ChosenAs":"top"}}}]}}"#,
        "`top` is not a chosen value"
    )]
    #[case::a_value_chosen_twice(
        r#"{"Spell":{"effects":[{"ChooseValue":{"kind":"Color","as":"it"}},{"ChooseValue":{"kind":"CardType","as":"it"}}]}}"#,
        "`it` is already bound"
    )]
    #[case::one_word_to_choose(
        r#"{"Spell":{"effects":[{"ChooseValue":{"kind":{"Options":["only"]},"as":"it"}}]}}"#,
        "a choice of words needs at least two"
    )]
    #[case::a_minimum_above_the_maximum(
        r#"{"Spell":{"effects":[{"ChooseValue":{"kind":{"Number":[5,1]},"as":"it"}}]}}"#,
        "the minimum 5 is above the maximum 1"
    )]
    #[case::a_vote_with_one_choice(
        r#"{"Spell":{"effects":[{"Vote":{"options":{"Named":["only"]}}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Vote: a vote has at least two choices"
    )]
    #[case::a_vote_on_names_that_binds_a_winner(
        r#"{"Spell":{"effects":[{"Vote":{"options":{"Named":["a","b"]},"as":"won"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Vote: a vote on named choices binds the choices, not a winner"
    )]
    #[case::r110_a_secret_choice_of_one_creature_type(
        r#"{"Spell":{"effects":[{"R110ChooseSecretly":{"CreatureType":["Human"]}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].R110ChooseSecretly: a secret choice of creature types offers two or more"
    )]
    #[case::r110_a_seat_in_a_card_file(
        r#"{"Spell":{"effects":[{"Draw":{"who":{"R110Seat":1}}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Draw.who: a seat is fixed by the engine and never named in a card file"
    )]
    #[case::a_vote_on_objects_with_no_winner_named(
        r#"{"Spell":{"effects":[{"Vote":{"options":{"Of":{"Each":[]}}}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Vote: a vote on players or objects names its winners"
    )]
    #[case::a_secret_vote_on_players_and_objects(
        r#"{"Spell":{"effects":[{"Vote":{"options":{"Of":{"Union":["EachPlayer",{"Each":[]}]}},"secret":true,"as":"won"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Vote: a secret vote is on players or on objects, not both"
    )]
    #[case::a_vote_name_bound_twice(
        r#"{"Spell":{"effects":[{"Vote":{"options":{"Named":["a","b"]}}},{"Vote":{"options":{"Named":["b","c"]}}}]}}"#,
        "`b` is already bound"
    )]
    #[case::the_name_of_a_choice_is_a_name(
        r#"{"Spell":{"effects":[{"Vote":{"options":{"Named":["Time","knowledge"]}}}]}}"#,
        "`Time` is not a name"
    )]
    #[case::bad_name(
        r#"{"Spell":{"effects":[{"LookAtTop":{"as":"Top Cards"}}]}}"#,
        "`Top Cards` is not a name"
    )]
    #[case::an_exile_of_the_top_bound_twice(
        r#"{"Spell":{"effects":[{"ExileTop":{"as":"impulse"}},{"ExileTop":{"as":"impulse"}}]}}"#,
        "`impulse` is already bound"
    )]
    #[case::an_exile_of_the_top_of_a_player_card(
        r#"{"Spell":{"effects":[{"ExileTop":{"who":{"Each":[]},"as":"impulse"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].ExileTop.who: expected a player but this is an object"
    )]
    #[case::a_permission_for_cards_nothing_exiled_named(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"impulse"},"play":true}},"duration":"UntilEndOfTurn"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Rule.rule.MayCast.only: `impulse` is not bound by an earlier step"
    )]
    #[case::a_permission_for_a_player(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"MayCast":{"from":"Exile","only":"You","play":true}},"duration":"UntilEndOfTurn"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Rule.rule.MayCast.only: expected an object but this is a player"
    )]
    #[case::a_spell_given_flying(
        r#"{"Static":{"affected":{"Each":["Spell"]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        "faces[0].abilities[0].Static.mods: a spell is given only convoke, improvise, delve, affinity or blitz by a static ability"
    )]
    #[case::a_permission_cost_with_no_part(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"MayCast":{"from":"Exile","additional":[]}},"duration":"UntilEndOfTurn"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Rule.rule.MayCast.additional: an additional cost of a cast permission names what is paid"
    )]
    #[case::a_permission_cost_that_taps_the_spell(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"MayCast":{"from":"Exile","additional":["Tap"]}},"duration":"UntilEndOfTurn"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Rule.rule.MayCast.additional: an additional cost of a cast permission is paid by the caster with no choice and not by the spell itself"
    )]
    #[case::a_permission_cost_with_x(
        r#"{"Spell":{"effects":[{"Rule":{"rule":{"MayCast":{"from":"Exile","additional":[{"Mana":"{X}"}]}},"duration":"UntilEndOfTurn"}}]}}"#,
        "faces[0].abilities[0].Spell.effects[0].Rule.rule.MayCast.additional: an additional cost of a cast permission has no X"
    )]
    #[case::a_chosen_opponent_is_a_player(
        r#"{"Spell":{"effects":[{"Choose":{"from":"Opponents","as":"foe"}},{"Destroy":{"what":{"Bound":"foe"}}}]}}"#,
        "faces[0].abilities[0].Spell.effects[1].Destroy.what: expected an object but this is a player"
    )]
    #[case::triggering_outside_a_trigger(
        r#"{"Spell":{"effects":[{"Draw":{"who":"Triggering"}}]}}"#,
        "`Triggering` is only valid in a triggered ability"
    )]
    #[case::player_where_object(
        r#"{"Spell":{"effects":[{"Destroy":{"what":"You"}}]}}"#,
        "expected an object but this is a player"
    )]
    #[case::object_where_player(
        r#"{"Spell":{"effects":[{"Draw":{"who":"This"}}]}}"#,
        "expected a player but this is an object"
    )]
    #[case::attaching_a_player(
        r#"{"Spell":{"effects":[{"Attach":{"what":"You","to":"This"}}]}}"#,
        "abilities[0].Spell.effects[0].Attach.what: expected an object but this is a player"
    )]
    #[case::a_number_read_before_it_is_kept(
        r#"{"Spell":{"effects":[{"GainLife":{"amount":{"Bound":"n"}}}]}}"#,
        "`n` is not a number kept by an earlier `Let`"
    )]
    #[case::a_number_kept_twice(
        r#"{"Spell":{"effects":[{"Let":{"as":"n","amount":1}},{"Let":{"as":"n","amount":2}}]}}"#,
        "`n` is already bound"
    )]
    #[case::a_pick_at_random_by_a_player(
        r#"{"Spell":{"effects":[{"Modal":{"who":"Opponents","at_random":true,"choose":{"min":1,"max":1},"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]}}"#,
        "a pick at random is made by no player"
    )]
    #[case::unknown_token(
        r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Named":"blood"}}}]}}"#,
        "unknown token `blood`"
    )]
    #[case::divided_without_division(
        r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"Divided"}}]}}"#,
        "`Divided` needs a target specification with `divide`"
    )]
    #[case::czh_a_cost_paid_the_card_does_not_offer(
        r#"{"Spell":{"effects":[{"If":{"condition":{"CastWith":"Alternative"},"then":[{"Draw":{}}]}}]}}"#,
        "needs an `AltCast` of that way"
    )]
    #[case::kicked_without_kicker(
        r#"{"Spell":{"effects":[{"If":{"condition":"Kicked","then":[{"Draw":{}}]}}]}}"#,
        "`Kicked` needs a Kicker"
    )]
    #[case::kicked_with_a_cost_no_kicker_has(
        r#"{"Spell":{"effects":[{"If":{"condition":{"KickedWith":"{W}"},"then":[{"Draw":{}}]}}]}}"#,
        "`KickedWith` needs a Kicker keyword with that cost"
    )]
    #[case::kicks_without_kicker(
        r#"{"Spell":{"effects":[{"Draw":{"count":"Kicks"}}]}}"#,
        "`Kicks` needs a Kicker"
    )]
    #[case::ep30_payments_without_a_cost(
        r#"{"Spell":{"effects":[{"Draw":{"count":"AdditionalPaid"}}]}}"#,
        "`AdditionalPaid` needs an additional cost"
    )]
    #[case::ep30_a_union_of_players_to_draw(
        r#"{"Spell":{"effects":[{"Draw":{"who":{"Union":["You","Opponents"]}}}]}}"#,
        "a union of references is read only as a damage recipient"
    )]
    #[case::r4704_a_union_of_objects_not_bound(
        r#"{"Spell":{"effects":[{"Exile":{"what":{"Union":["This",{"Each":[{"Type":"Land"}]}]}}}]}}"#,
        "a union of references is read only as a damage recipient"
    )]
    #[case::modal_not_alone(
        r#"{"Spell":{"effects":[{"Draw":{}},{"Modal":{"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"Draw":{}}]}]}}]}}"#,
        "`Modal` must be the only effect"
    )]
    #[case::a_pick_at_random_of_up_to_one(
        r#"{"Spell":{"effects":[{"Modal":{"at_random":true,"choose":{"min":0,"max":1},"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"Draw":{}}]}]}}]}}"#,
        "chooses a fixed number of modes, none twice"
    )]
    #[case::a_pick_at_random_that_repeats(
        r#"{"Spell":{"effects":[{"Modal":{"at_random":true,"repeat":true,"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"Draw":{}}]}]}}]}}"#,
        "chooses a fixed number of modes, none twice"
    )]
    #[case::a_fresh_mode_that_repeats(
        r#"{"Spell":{"effects":[{"Modal":{"once_each_turn":true,"repeat":true,"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"Draw":{}}]}]}}]}}"#,
        "cannot repeat"
    )]
    #[case::c11d_a_mode_once_ever_that_repeats(
        r#"{"Spell":{"effects":[{"Modal":{"once_ever":true,"repeat":true,"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"Draw":{}}]}]}}]}}"#,
        "cannot repeat or be chosen once each turn"
    )]
    #[case::empty_spell(r#"{"Spell":{"effects":[]}}"#, "needs at least one effect")]
    #[case::empty_clause_reason(
        r#"{"Manual":{"reason":" ","span":{"start":1,"end":4}}}"#,
        "needs a reason"
    )]
    #[case::backwards_span(
        r#"{"Manual":{"reason":"x","span":{"start":4,"end":4}}}"#,
        "the span is empty or backwards"
    )]
    #[case::any_of_alone(
        r#"{"Triggered":{"when":{"AnyOf":[{"Attacks":{"what":["This"]}}]},"effects":[{"Draw":{}}]}}"#,
        "`AnyOf` needs at least two patterns"
    )]
    fn each_rule_names_its_path(#[case] ability: &str, #[case] expected: &str) {
        let found = problems(ability);
        assert!(
            found.iter().any(|p| p.contains(expected)),
            "wanted {expected:?} in {found:#?}"
        );
    }

    #[rstest]
    #[case::bad_uuid("oracle_id", "\"nope\"", "not a lowercase UUID")]
    #[case::name("name", "\"Other\"", "the name is the face names joined")]
    fn card_level_rules(#[case] field: &str, #[case] value: &str, #[case] expected: &str) {
        let mut json: serde_json::Value = serde_json::to_value(card("")).unwrap();
        json[field] = serde_json::from_str(value).unwrap();
        let bad: Card = serde_json::from_value(json).unwrap();
        let found = check_card(&bad, &BTreeSet::new());
        assert!(
            found.iter().any(|p| p.message.contains(expected)),
            "{found:#?}"
        );
    }

    /// What a step took or chose stays readable after a branch or a declined choice, which reads empty ("if you don't").
    #[rstest]
    #[case::a_declined_sacrifice(
        r#"{"Spell":{"effects":[{"May":{"effects":[{"Sacrifice":{"filter":[{"Type":"Creature"}],"as":"gone"}}]}},{"If":{"condition":{"CountOf":{"op":"Eq","right":0,"selector":[],"subject":{"Bound":"gone"}}},"then":[{"Draw":{}}]}}]}}"#,
        &[]
    )]
    #[case::a_discard_in_a_branch(
        r#"{"Spell":{"effects":[{"If":{"condition":"YourTurn","then":[{"Discard":{"as":"thrown"}}]}},{"Draw":{"count":{"Count":[{"Is":{"Bound":"thrown"}}]}}}]}}"#,
        &[]
    )]
    #[case::a_search_in_a_declined_choice(
        r#"{"Spell":{"effects":[{"May":{"effects":[{"Search":{"as":"found","filter":[{"Subtype":"Food"}]}}]}},{"If":{"condition":{"CountOf":{"op":"Eq","right":0,"selector":[],"subject":{"Bound":"found"}}},"then":[{"Draw":{}}]}}]}}"#,
        &[]
    )]
    #[case::a_look_stays_in_its_choice(
        r#"{"Spell":{"effects":[{"May":{"effects":[{"LookAtTop":{"as":"top"}}]}},{"Reveal":{"what":{"Bound":"top"}}}]}}"#,
        &["faces[0].abilities[0].Spell.effects[1].Reveal.what: `top` is not bound by an earlier step"]
    )]
    #[case::the_same_name_in_two_branches(
        r#"{"Spell":{"effects":[{"If":{"condition":"YourTurn","then":[{"Sacrifice":{"filter":["This"],"as":"gone"}}],"otherwise":[{"Sacrifice":{"filter":["This"],"as":"gone"}}]}}]}}"#,
        &[]
    )]
    #[case::picks_gathered_over_a_repeat(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"each","effects":[{"Choose":{"who":{"Bound":"each"},"from":{"Each":[{"Type":"Creature"}]},"as":"pick"}},{"Bind":{"what":{"Bound":"pick"},"as":"picks","adds":true}}]}},{"Destroy":{"what":{"Bound":"picks"}}}]}}"#,
        &[]
    )]
    #[case::a_plain_bind_stays_in_its_pass(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"each","effects":[{"Choose":{"who":{"Bound":"each"},"from":{"Each":[{"Type":"Creature"}]},"as":"pick"}},{"Bind":{"what":{"Bound":"pick"},"as":"picks"}}]}},{"Destroy":{"what":{"Bound":"picks"}}}]}}"#,
        &["faces[0].abilities[0].Spell.effects[1].Destroy.what: `picks` is not bound by an earlier step"]
    )]
    fn r1g_taken_names_outlive_their_branch(#[case] ability: &str, #[case] expected: &[&str]) {
        assert_eq!(problems(ability), expected, "{ability}");
    }

    /// A reflexive trigger is an ability of its own (CR 603.12): "When you do, choose two —" is modal when the `Modal` is
    /// the only effect of the trigger, and refused beside another effect of it.
    #[rstest]
    #[case::alone(r#"[{"Modal":{"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]"#, false)]
    #[case::beside_a_draw(r#"[{"Draw":{}},{"Modal":{"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]"#, true)]
    fn dk25_a_reflexive_trigger_may_be_modal(#[case] effects: &str, #[case] refused: bool) {
        let json = format!(
            r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"effects":[{{"Pay":{{"cost":[{{"Sacrifice":{{"filter":[{{"Type":"Creature"}},"Other"]}}}}],"paid":[{{"Reflexive":{{"effects":{effects}}}}}]}}}}]}}}}"#
        );
        let found = problems(&json);
        assert_eq!(
            found
                .iter()
                .any(|p| p.contains("`Modal` must be the only effect")),
            refused,
            "{found:?}"
        );
    }

    /// A modal ability may choose up to a number the game decides; only a fixed choice past the modes is refused.
    #[rstest]
    #[case::a_fixed_count_past_the_modes("3", true)]
    #[case::a_choice_between_fixed_counts_past_the_modes(
        r#"{"When":{"condition":"YourTurn","then":4,"otherwise":1}}"#,
        true
    )]
    #[case::a_choice_within_the_modes(
        r#"{"When":{"condition":"YourTurn","then":2,"otherwise":1}}"#,
        false
    )]
    #[case::a_count_the_game_decides(r#"{"Players":"Opponents"}"#, false)]
    fn r1g_a_modal_most_is_read_by_its_value(#[case] most: &str, #[case] refused: bool) {
        let json = format!(
            r#"{{"Spell":{{"effects":[{{"Modal":{{"choose":{{"min":1,"max":{most}}},"modes":[{{"effects":[{{"Draw":{{}}}}]}},{{"effects":[{{"GainLife":{{"amount":1}}}}]}}]}}}}]}}}}"#
        );
        let found = problems(&json);
        assert_eq!(
            found
                .iter()
                .any(|p| p.contains("more modes than there are")),
            refused,
            "{found:?}"
        );
    }

    #[rstest]
    #[case::full_with_clause(
        "Full",
        r#"{"Manual":{"reason":"x","span":{"start":0,"end":3}}}"#,
        "Full cards have no clauses"
    )]
    #[case::partial_without_clause(
        "Partial",
        r#"{"Keyword":"Flying"}"#,
        "Partial cards have at least one clause"
    )]
    #[case::manual_with_abilities(
        "Manual",
        r#"{"Keyword":"Flying"}"#,
        "Manual cards have no abilities"
    )]
    fn status_matches_the_abilities(
        #[case] status: &str,
        #[case] ability: &str,
        #[case] expected: &str,
    ) {
        let mut bad = card(ability);
        bad.impl_status = serde_json::from_str(&format!("\"{status}\"")).unwrap();
        let found = check_card(&bad, &BTreeSet::new());
        assert!(
            found.iter().any(|p| p.message.contains(expected)),
            "{found:#?}"
        );
    }

    #[test]
    fn overlapping_clauses_are_refused() {
        let found = problems(
            r#"{"Manual":{"reason":"a","span":{"start":0,"end":5}}},{"Manual":{"reason":"b","span":{"start":4,"end":9}}}"#,
        );
        assert!(
            found
                .iter()
                .any(|p| p.contains("overlaps an earlier clause")),
            "{found:#?}"
        );
    }

    #[test]
    fn a_missing_fingerprint_is_refused_for_live_rules_only() {
        let mut bad = card("");
        bad.faces[0].oracle_fingerprint = String::new();
        assert!(
            check_card(&bad, &BTreeSet::new())
                .iter()
                .any(|p| p.message.contains("fingerprint"))
        );
        bad.impl_status = ImplStatus::Manual;
        assert_eq!(check_card(&bad, &BTreeSet::new()), Vec::<Problem>::new());
    }

    /// A replacement whose steps read the event it replaces: `when`, `Instead` steps, the problems.
    #[rstest]
    #[case::that_player_loses_that_much(
        r#"{"LifeGain":{"who":"Opponents"}}"#,
        r#"[{"LoseLife":{"who":"Triggering","amount":"Triggering"}}]"#,
        &[]
    )]
    #[case::the_source_deals_it_elsewhere(
        r#"{"Damage":{"to":"You"}}"#,
        r#"[{"DealDamage":{"source":"Dealer","to":"Attached","amount":"Triggering"}}]"#,
        &[]
    )]
    #[case::that_card_is_exiled(
        r#"{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}}"#,
        r#"[{"Exile":{"what":"Triggering"}}]"#,
        &[]
    )]
    #[case::no_source_but_of_damage(
        r#"{"LifeGain":{"who":"Opponents"}}"#,
        r#"[{"DealDamage":{"source":"Dealer","to":"Triggering","amount":"Triggering"}}]"#,
        &["faces[0].abilities[0].Replacement.by.Instead[0].DealDamage.source: `Dealer` is the source of damage: only a `Damage` replacement has one"]
    )]
    fn w5d_a_replacement_reads_the_event_it_replaces(
        #[case] when: &str,
        #[case] steps: &str,
        #[case] expected: &[&str],
    ) {
        let json = format!(r#"{{"Replacement":{{"when":{when},"by":{{"Instead":{steps}}}}}}}"#);
        assert_eq!(problems(&json), expected, "{json}");
    }

    #[rstest]
    #[case::a_draw(r#"[{"Draw":{}}]"#, &[])]
    #[case::a_may(r#"[{"May":{"effects":[{"Draw":{}}]}}]"#, &[])]
    #[case::one_way_of_two(r#"[{"OneOf":{"options":[[{"Draw":{}}],[{"GainLife":{"amount":1}}]]}}]"#, &[])]
    #[case::tap_or_untap(r#"[{"TapOrUntap":{"what":"Triggering"}}]"#, &[])]
    #[case::modes(r#"[{"Modal":{"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":1}}]}]}}]"#, &["ReplaceBy.Instead.Modal"])]
    #[case::a_payment_inside_a_may(r#"[{"May":{"effects":[{"Pay":{"cost":"{1}","paid":[{"Draw":{}}]}}]}}]"#, &["ReplaceBy.Instead.Pays"])]
    #[case::a_payment_in_a_reflexive_trigger(r#"[{"Exile":{"what":"Triggering"}},{"Reflexive":{"effects":[{"Pay":{"cost":"{2}","paid":[{"Draw":{}}]}}]}}]"#, &[])]
    #[case::amass_inside_an_if(r#"[{"If":{"condition":"YourTurn","then":[{"Amass":{"subtype":"Orc","count":1}}]}}]"#, &["ReplaceBy.Instead.Waits"])]
    #[case::flips_until_a_loss(r#"[{"FlipCoin":{"until":true,"win":[{"Draw":{}}]}}]"#, &["ReplaceBy.Instead.Waits"])]
    #[case::a_single_flip(r#"[{"FlipCoin":{"win":[{"Draw":{}}]}}]"#, &[])]
    fn w5d_steps_the_engine_cannot_run_in_an_event_are_named_apart(
        #[case] steps: &str,
        #[case] skipped: &[&str],
    ) {
        let json = format!(
            r#"{{"Replacement":{{"when":{{"LifeGain":{{}}}},"by":{{"Instead":{steps}}}}}}}"#
        );
        let ability: Ability = serde_json::from_str(&json).unwrap();
        let named: Vec<String> = used_primitives(&ability)
            .into_iter()
            .filter(|name| name.starts_with("ReplaceBy.Instead."))
            .collect();
        assert_eq!(named, skipped, "{json}");
    }

    #[test]
    fn w5d_outside_a_replacement_the_event_is_still_unnamed() {
        let found =
            problems(r#"{"Spell":{"effects":[{"LoseLife":{"who":"Triggering","amount":1}}]}}"#);
        assert!(
            found
                .iter()
                .any(|p| p.contains("`Triggering` is only valid in a triggered ability")),
            "{found:?}"
        );
    }

    #[rstest]
    #[case::two(2, true)]
    #[case::eight(8, true)]
    #[case::one(1, false)]
    #[case::nine(9, false)]
    fn r1c_a_choice_of_lists_has_two_to_eight_options(#[case] options: usize, #[case] fine: bool) {
        let lists = vec![r#"[{"GainLife":{"amount":1}}]"#; options].join(",");
        let found = problems(&format!(
            r#"{{"Spell":{{"effects":[{{"OneOf":{{"options":[{lists}]}}}}]}}}}"#
        ));
        let flagged = found.iter().any(|p| p.contains("two to eight options"));
        assert_eq!(flagged, !fine, "{found:?}");
    }

    /// A batch of targets is of one spell or ability; a land enters tapped only where one may be played; colorless mana pays
    /// as any color only for a card a permission lets be cast.
    #[rstest]
    #[case::targets(r#"{"Triggered":{"when":{"Batch":{"AnyOf":[{"PlayerBecomesTarget":{"who":"You"}},{"BecomesTarget":{"what":[{"ControlledBy":"You"}]}}]}},"effects":[{"Draw":{}}]}}"#, true)]
    #[case::targets_and_more(r#"{"Triggered":{"when":{"Batch":{"AnyOf":[{"PlayerBecomesTarget":{"who":"You"}},{"SpellCast":{"by":"You"}}]}},"effects":[{"Draw":{}}]}}"#, false)]
    #[case::land_played(r#"{"Rule":{"rule":{"MayCast":{"from":"Graveyard","play":true,"riders":["LandEntersTapped"]}}}}"#, true)]
    #[case::only_cast(
        r#"{"Rule":{"rule":{"MayCast":{"from":"Graveyard","riders":["LandEntersTapped"]}}}}"#,
        false
    )]
    #[case::colorless_for_a_permission(
        r#"{"Rule":{"rule":{"MayCast":{"from":"Graveyard","spend_as":"ColorlessAsAnyColor"}}}}"#,
        true
    )]
    #[case::colorless_for_all(
        r#"{"Rule":{"rule":{"SpendManaAs":{"who":"You","spend_as":"ColorlessAsAnyColor"}}}}"#,
        false
    )]
    #[case::clread16_free_from_no_zone(
        r#"{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"}],"free":true}}}}"#,
        false
    )]
    #[case::clread16_another_cost_from_no_zone(
        r#"{"Rule":{"rule":{"MayCast":{"rather":[{"PayLife":2}]}}}}"#,
        false
    )]
    #[case::clread16_free_for_every_cast(r#"{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"}],"free":true,"any_cast":true}}}}"#, true)]
    #[case::clread16_free_from_a_hand(
        r#"{"Rule":{"rule":{"MayCast":{"from":"Hand","free":true}}}}"#,
        true
    )]
    #[case::mana_as_any_type_for_casts_anyone_makes(
        r#"{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"}],"spend_as":"AnyType"}}}}"#,
        false
    )]
    #[case::a_rider_on_the_mana(
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]},"when_spent":{"spell":{"types":["Instant"]},"effects":[{"CopySpell":{"what":"Triggering","new_targets":true}}]}}}]}}"#,
        true
    )]
    #[case::a_rider_copies_the_ability_the_mana_paid_for(
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Blue"]},"when_spent":{"spell":{},"abilities":true,"effects":[{"CopyAbility":{"what":"Dealer","new_targets":true}}]}}}]}}"#,
        true
    )]
    #[case::a_rider_for_spells_names_no_ability(
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Blue"]},"when_spent":{"spell":{},"effects":[{"CopyAbility":{"what":"Dealer","new_targets":true}}]}}}]}}"#,
        false
    )]
    #[case::a_rider_as_a_use_of_the_mana(
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]},"only":[{"When":{"spell":{"types":["Instant"]},"effects":[{"CopySpell":{"what":"Triggering","new_targets":true}}]}}]}}]}}"#,
        false
    )]
    fn en1_the_pieces_are_refused_where_they_mean_nothing(#[case] json: &str, #[case] valid: bool) {
        let found = problems(json);
        assert_eq!(found.is_empty(), valid, "{found:?}");
    }
}

#[cfg(test)]
mod printed_keywords {
    //! Goal: a Scryfall keyword counts as present when an ability has it (a "Partner with" card has `Partner` too), an ability grants it (a static `AddKeyword`, a token's keyword) or a `Manual` clause names it at the end of a word in its face's printed text (`Mountainwalk` names `Landwalk`), and as missing otherwise.
    use super::*;
    use rstest::rstest;

    const ID: &str = "4457ed35-7c10-48c8-9776-456485fdf070";
    const BIRD: &str = "Creature \u{2014} Bird";
    const AURA: &str = "Enchantment \u{2014} Aura";
    /// The one other imported card: the partner a "Partner with" card names.
    const PARTNER: &str = "Pir, Imaginative Rascal";

    /// Every problem of a rules file against its imported card, one `(type line, oracle text, abilities)` per face.
    fn problems(status: &str, faces: &[(&str, &str, &str)], keywords: &[&str]) -> Vec<String> {
        let names: Vec<String> = (0..faces.len()).map(|i| format!("Face {i}")).collect();
        let name = names.join(" // ");
        let rules: Vec<String> = faces
            .iter()
            .zip(&names)
            .map(|((_, text, abilities), face)| {
                let fingerprint = oracle_fingerprint(text);
                format!(
                    r#"{{"name":"{face}","oracle_fingerprint":"{fingerprint}","abilities":[{abilities}]}}"#
                )
            })
            .collect();
        let json = format!(
            r#"{{"oracle_id":"{ID}","name":"{name}","impl_status":"{status}","faces":[{}]}}"#,
            rules.join(",")
        );
        let card: Card = serde_json::from_str(&json).unwrap();
        let shown = PrintedCard {
            layout: String::new(),
            oracle_id: ID.into(),
            name,
            keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
            faces: faces
                .iter()
                .zip(&names)
                .map(|((type_line, text, _), face)| PrintedFace {
                    name: face.clone(),
                    type_line: (*type_line).into(),
                    oracle_text: (*text).into(),
                    ..PrintedFace::default()
                })
                .collect(),
        };
        let known = BTreeSet::from([PARTNER.to_lowercase()]);
        check_printed(&card, &shown, &known, &BTreeSet::new())
            .into_iter()
            .map(|problem| problem.message)
            .collect()
    }

    #[rstest]
    #[case::a_token_only_name("Vecna", true)]
    #[case::an_imported_name("Pir, Imaginative Rascal", true)]
    #[case::an_unknown_name("Vecnar", false)]
    fn r6018_a_card_may_name_a_token_only_name(#[case] name: &str, #[case] fine: bool) {
        let abilities = format!(
            r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}},{{"Named":"{name}"}}]}},"mods":[{{"AddKeyword":"Flying"}}]}}}}"#
        );
        let found = problems(
            "Full",
            &[(BIRD, "Creatures named X have flying.", &abilities)],
            &[],
        );
        let named = found
            .iter()
            .any(|problem| problem.contains("no imported card is named"));
        assert_eq!(named, !fine, "{found:?}");
    }

    #[rstest]
    #[case::a_clause_names_the_keyword(
        "Partial",
        &[(BIRD, "Flying", r#"{"Manual":{"reason":"x","span":{"start":0,"end":6}}}"#)],
        &["Flying"],
        &[]
    )]
    #[case::the_clause_is_longer_than_the_keyword(
        "Partial",
        &[(BIRD, "Flying\nDraw a card.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":19}}}"#)],
        &["Flying"],
        &[]
    )]
    #[case::capitals_differ_from_scryfalls(
        "Partial",
        &[(BIRD, "Gets first strike.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":18}}}"#)],
        &["First strike"],
        &[]
    )]
    #[case::the_keyword_is_named_nowhere(
        "Partial",
        &[(BIRD, "Draw a card.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":12}}}"#)],
        &["Flying"],
        &["Flying"]
    )]
    #[case::a_full_card_has_no_clause_to_name_it(
        "Full",
        &[(BIRD, "Fear", r#"{"Keyword":"Reach"}"#)],
        &["Fear"],
        &["Fear"]
    )]
    #[case::hexproof_from_is_listed_as_hexproof(
        "Full",
        &[(BIRD, "Hexproof from black", r#"{"Keyword":{"HexproofFrom":[{"Color":"Black"}]}}"#)],
        &["Hexproof"],
        &[]
    )]
    #[case::an_exert_cost_is_listed_as_exert(
        "Full",
        &[(BIRD, "{T}, Exert: Draw a card.", r#"{"Activated":{"cost":["Tap","Exert"],"effects":[{"Draw":{}}]}}"#)],
        &["Exert"],
        &[]
    )]
    #[case::a_filter_that_names_reach_lists_reach(
        "Full",
        &[(BIRD, "Search for a creature with reach.", r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"HasKeyword":"Reach"}]}}}]}}"#)],
        &["Reach"],
        &[]
    )]
    #[case::a_full_card_with_the_ability_passes(
        "Full",
        &[(BIRD, "Flying", r#"{"Keyword":"Flying"}"#)],
        &["Flying"],
        &[]
    )]
    #[case::plainscycling_is_cycling(
        "Partial",
        &[(BIRD, "Plainscycling {2}", r#"{"Manual":{"reason":"x","span":{"start":0,"end":17}}}"#)],
        &["Plainscycling", "Cycling"],
        &[]
    )]
    #[case::plainscycling_is_typecycling(
        "Partial",
        &[(BIRD, "Plainscycling {2}", r#"{"Manual":{"reason":"x","span":{"start":0,"end":17}}}"#)],
        &["Plainscycling", "Typecycling"],
        &[]
    )]
    #[case::a_typecycling_ability_is_cycling_and_typecycling(
        "Full",
        &[(BIRD, "Plainscycling {2}", r#"{"Keyword":{"Typecycling":{"find":[{"Subtype":"Plains"}],"cost":[{"Mana":"{2}"}]}}}"#)],
        &["Plainscycling", "Landcycling", "Typecycling", "Cycling"],
        &[]
    )]
    #[case::cycling_is_not_typecycling(
        "Partial",
        &[(BIRD, "Cycling {2}", r#"{"Manual":{"reason":"x","span":{"start":0,"end":11}}}"#)],
        &["Typecycling"],
        &["Typecycling"]
    )]
    #[case::an_aura_grants_a_keyword(
        "Partial",
        &[(
            AURA,
            "Enchant creature\nEnchanted creature has flying.",
            r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}},{"Manual":{"reason":"x","span":{"start":17,"end":47}}}"#
        )],
        &["Enchant", "Flying"],
        &[]
    )]
    #[case::the_clause_is_over_another_span(
        "Partial",
        &[(BIRD, "Flying\nDraw a card.", r#"{"Manual":{"reason":"x","span":{"start":7,"end":19}}}"#)],
        &["Flying"],
        &["Flying"]
    )]
    #[case::the_span_ends_before_the_keyword_does(
        "Partial",
        &[(BIRD, "Flying", r#"{"Manual":{"reason":"x","span":{"start":0,"end":5}}}"#)],
        &["Flying"],
        &["Flying"]
    )]
    #[case::offsets_count_characters_not_bytes(
        "Partial",
        &[(BIRD, "\u{2022} Flying", r#"{"Manual":{"reason":"x","span":{"start":2,"end":8}}}"#)],
        &["Flying"],
        &[]
    )]
    #[case::a_clause_is_read_in_its_own_face(
        "Partial",
        &[
            (BIRD, "Draw a card.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":12}}}"#),
            (BIRD, "Flying", r#"{"Manual":{"reason":"x","span":{"start":0,"end":6}}}"#),
        ],
        &["Flying"],
        &[]
    )]
    #[case::a_clause_is_not_read_in_another_face(
        "Partial",
        &[
            (BIRD, "Flying", ""),
            (BIRD, "Draw a card.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":6}}}"#),
        ],
        &["Flying"],
        &["Flying"]
    )]
    #[case::an_ability_on_the_other_face_counts(
        "Partial",
        &[
            (BIRD, "Flying", r#"{"Keyword":"Flying"}"#),
            (BIRD, "Draw a card.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":12}}}"#),
        ],
        &["Flying"],
        &[]
    )]
    #[case::a_full_partner_with_card_has_partner(
        "Full",
        &[(BIRD, "Partner with Pir, Imaginative Rascal", r#"{"Keyword":{"PartnerWith":"Pir, Imaginative Rascal"}}"#)],
        &["Partner with", "Partner"],
        &[]
    )]
    #[case::a_partial_partner_with_card_has_partner(
        "Partial",
        &[(
            BIRD,
            "Partner with Pir, Imaginative Rascal\nHaste",
            r#"{"Keyword":{"PartnerWith":"Pir, Imaginative Rascal"}},{"Manual":{"reason":"x","span":{"start":37,"end":42}}}"#
        )],
        &["Partner with", "Partner"],
        &[]
    )]
    #[case::partner_is_not_partner_with(
        "Full",
        &[(BIRD, "Partner", r#"{"Keyword":"Partner"}"#)],
        &["Partner with"],
        &["Partner with"]
    )]
    #[case::a_grant_to_the_enchanted_creature_has_the_keyword(
        "Full",
        &[(
            AURA,
            "Enchant creature\nEnchanted creature has flying, first strike, and vigilance.",
            r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}},{"Static":{"affected":"Attached","mods":[{"AddKeyword":"Flying"},{"AddKeyword":"FirstStrike"},{"AddKeyword":"Vigilance"}]}}"#
        )],
        &["Enchant", "First strike"],
        &[]
    )]
    #[case::a_grant_to_other_creatures_has_the_keyword(
        "Full",
        &[(
            BIRD,
            "Other Soldiers you control have trample.",
            r#"{"Static":{"affected":{"Each":[{"Subtype":"Soldier"},"Other",{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Trample"}]}}"#
        )],
        &["Trample"],
        &[]
    )]
    #[case::a_token_with_the_keyword_has_it(
        "Full",
        &[(
            "Sorcery",
            "Create a 1/1 white Spirit creature token with flying.",
            r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"}]}}}}]}}"#
        )],
        &["Flying"],
        &[]
    )]
    #[case::a_grant_of_another_keyword_is_no_grant_of_this_one(
        "Full",
        &[(
            AURA,
            "Enchant creature\nEnchanted creature has reach.",
            r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}},{"Static":{"affected":"Attached","mods":[{"AddKeyword":"Reach"}]}}"#
        )],
        &["Enchant", "Flying"],
        &["Flying"]
    )]
    #[case::taking_a_keyword_away_is_no_grant(
        "Full",
        &[(
            AURA,
            "Enchant creature\nEnchanted creature loses flying.",
            r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}},{"Static":{"affected":"Attached","mods":[{"RemoveKeyword":"Flying"}]}}"#
        )],
        &["Enchant", "Flying"],
        &["Flying"]
    )]
    #[case::trample_over_planeswalkers_lists_trample(
        "Full",
        &[(BIRD, "Trample over planeswalkers", r#"{"Keyword":"TrampleOverPlaneswalkers"}"#)],
        &["Trample"],
        &[]
    )]
    #[case::trample_over_planeswalkers_lists_no_other_keyword(
        "Full",
        &[(BIRD, "Trample over planeswalkers", r#"{"Keyword":"TrampleOverPlaneswalkers"}"#)],
        &["Trample", "Flying"],
        &["Flying"]
    )]
    #[case::a_card_without_a_grant_or_a_clause_lacks_the_keyword(
        "Full",
        &[(BIRD, "Haste", r#"{"Keyword":"Haste"}"#)],
        &["Haste", "Trample"],
        &["Trample"]
    )]
    #[case::mountainwalk_names_landwalk(
        "Partial",
        &[(BIRD, "Flying, mountainwalk", r#"{"Manual":{"reason":"x","span":{"start":0,"end":20}}}"#)],
        &["Landwalk"],
        &[]
    )]
    #[case::a_walk_without_letters_before_it_is_no_landwalk(
        "Partial",
        &[(BIRD, "Take a walk", r#"{"Manual":{"reason":"x","span":{"start":0,"end":11}}}"#)],
        &["Landwalk"],
        &["Landwalk"]
    )]
    #[case::flashback_is_not_flash(
        "Partial",
        &[(BIRD, "Flashback {2}{R}", r#"{"Manual":{"reason":"x","span":{"start":0,"end":16}}}"#)],
        &["Flash"],
        &["Flash"]
    )]
    #[case::the_keyword_ends_at_punctuation(
        "Partial",
        &[(BIRD, "Gains flash.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":12}}}"#)],
        &["Flash"],
        &[]
    )]
    #[case::the_keyword_ends_at_a_dash(
        "Partial",
        &[(BIRD, "Ward\u{2014}Pay 3 life.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":16}}}"#)],
        &["Ward"],
        &[]
    )]
    #[case::the_keyword_ends_at_a_space(
        "Partial",
        &[(BIRD, "Gains flash until end of turn.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":30}}}"#)],
        &["Flash"],
        &[]
    )]
    #[case::the_span_ends_where_the_keyword_does(
        "Partial",
        &[(BIRD, "Flashback {2}{R}", r#"{"Manual":{"reason":"x","span":{"start":0,"end":5}}}"#)],
        &["Flash"],
        &[]
    )]
    #[case::a_later_occurrence_counts(
        "Partial",
        &[(BIRD, "Flashback and flash", r#"{"Manual":{"reason":"x","span":{"start":0,"end":19}}}"#)],
        &["Flash"],
        &[]
    )]
    #[case::becomes_plotted_names_plot(
        "Partial",
        &[(BIRD, "Exile target spell. It becomes plotted.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":39}}}"#)],
        &["Plot"],
        &[]
    )]
    #[case::sunburst_as_the_number_of_modular(
        "Full",
        &[(BIRD, "Modular—Sunburst", r#"{"Keyword":{"MacroX":{"name":"modular","x":"ColorsSpent"}}}"#)],
        &["Modular", "Sunburst"],
        &[]
    )]
    #[case::modular_counted_otherwise(
        "Full",
        &[(BIRD, "Modular 2", r#"{"Keyword":{"Macro":{"name":"modular","amount":2}}}"#)],
        &["Sunburst"],
        &["Sunburst"]
    )]
    #[case::enchanted_is_not_enchant(
        "Partial",
        &[(AURA, "Enchanted creature has flying.", r#"{"Manual":{"reason":"x","span":{"start":0,"end":30}}}"#)],
        &["Enchant"],
        &["Enchant"]
    )]
    fn a_keyword_is_present_when_an_ability_has_or_grants_it_or_a_clause_names_it(
        #[case] status: &str,
        #[case] faces: &[(&str, &str, &str)],
        #[case] keywords: &[&str],
        #[case] missing: &[&str],
    ) {
        let expected: Vec<String> = missing
            .iter()
            .map(|keyword| {
                format!("the imported card has the keyword `{keyword}` but no face has it")
            })
            .collect();
        assert_eq!(problems(status, faces, keywords), expected);
    }

    #[test]
    fn a_clause_past_the_text_names_nothing() {
        let found = problems(
            "Partial",
            &[(
                BIRD,
                "Flying",
                r#"{"Manual":{"reason":"x","span":{"start":0,"end":99}}}"#,
            )],
            &["Flying"],
        );
        assert_eq!(
            found,
            [
                "the span ends past the oracle text (6 characters)",
                "the imported card has the keyword `Flying` but no face has it",
            ]
        );
    }
}

impl Walker<'_> {
    /// "During that combat phase" (`Duration::R109ThatCombat`): an engine piece, and a rules file names the phase as 0
    /// because the engine marks it as the effect begins.
    fn r109_that_combat(&mut self, duration: &Duration) {
        if let Duration::R109ThatCombat(mark) = duration {
            self.uses("Duration", "R109ThatCombat");
            if *mark != 0 {
                self.problem("\"during that combat phase\" is written as R109ThatCombat 0");
            }
        }
    }

    /// A logged keyword action: one of the actions a step performs, with the parts that action has and no others.
    fn l31a_performed(
        &mut self,
        action: crate::did::Action,
        who: &Ref,
        times: &Amount,
        (card, value, to): (Option<&Ref>, Option<&Amount>, Option<&Ref>),
    ) {
        use crate::did::Action;
        self.at("who", |w| w.reference(who, Kind::Player));
        self.at("times", |w| w.amount(times));
        if let Some(card) = card {
            self.at("card", |w| w.reference(card, Kind::Object));
        }
        if let Some(value) = value {
            self.at("value", |w| w.amount(value));
        }
        if let Some(to) = to {
            self.at("to", |w| w.reference(to, Kind::Player));
        }
        let fits = match action {
            Action::Investigated
            | Action::Waterbent
            | Action::Earthbent
            | Action::Firebent
            | Action::Airbent => card.is_none() && value.is_none() && to.is_none(),
            Action::Discovered => value.is_some() && to.is_none(),
            Action::ManifestedDread => value.is_none() && to.is_none(),
            Action::GaveGift => card.is_none() && value.is_none() && to.is_some(),
            Action::PaidCumulativeUpkeep | Action::DeclinedCumulativeUpkeep | Action::PaidEcho => {
                card.is_some() && value.is_none() && to.is_none()
            }
            _ => false,
        };
        if !fits {
            self.problem(format!(
                "`Performed` logs investigate, discover (with a value), manifest dread, a gift (to a player) or an upkeep cost paid or not (of a card), not {action:?} with these parts"
            ));
        }
    }
}
