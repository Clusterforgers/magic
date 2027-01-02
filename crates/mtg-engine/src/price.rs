//! What a cost asks of a player: the `{T}`, the sacrifice, exile or discard of the source, the mana and the other parts
//! of an ability's cost (`parts`) the engine pays, and the mana sources that may pay it.

use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol};

use crate::mana::{ManaOption, reserve_energy};
use crate::parts::{Part, Payer};
use crate::priority::mana_options;
use crate::resolve::Scope;
use crate::state::GameState;

mod shared_picks;

/// What paying a cost does to its source besides tapping it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Leaves {
    /// The source stays where it is.
    #[default]
    Stays,
    /// It is sacrificed from the battlefield.
    Sacrificed,
    /// It is exiled from the zone it is in.
    Exiled,
    /// It is discarded from the hand.
    Discarded,
}

/// The parts of a cost the engine pays today.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Price {
    /// The source is tapped.
    pub(crate) tap: bool,
    /// The source is untapped (`{Q}`, CR 107.6): only an ability of a tapped permanent pays it.
    pub(crate) untap: bool,
    /// What happens to the source.
    pub(crate) leaves: Leaves,
    /// Every mana part together, without its `{X}`; `None` for a cost without mana.
    pub(crate) mana: Option<ManaCost>,
    /// How many `{X}` the mana parts hold; each costs X generic mana once X is announced.
    pub(crate) x: u32,
    /// "Spend only black mana on X": the symbol each mana of an `{X}` becomes instead of generic (a color, or the hybrid
    /// of two colors for "black and/or red").
    pub(crate) x_color: Option<ManaSymbol>,
    /// How much of the mana is a waterbend cost: artifacts and creatures tapped may pay for it, each {1} (Avatar).
    pub(crate) waterbend: u32,
    /// How many `{X}` are waterbend costs ("Waterbend {X}").
    pub(crate) waterbend_x: u32,
    /// What helps pay that part: artifacts and creatures for a waterbend, creatures alone for `CostItem::CreaturesHelpPay`.
    pub(crate) helpers: crate::help::Helpers,
    /// The other parts, in the order the cost prints them: life, counters removed, the objects the player picks.
    pub(crate) parts: Vec<Part>,
    /// The parts are paid for a spell being cast: the card itself is never picked for them.
    pub(crate) casting: bool,
    /// The changes the ability prints of its own cost (`CostItem::Changed`), applied to the mana as it is activated.
    pub(crate) changes: Vec<CostItem>,
    /// The permanent whose static ability gave the ability this pays for (`Ref::Granter`).
    pub(crate) granter: Option<ObjectId>,
    /// What the price is paid for: a cost, or a resolving effect (`r4707_pay_costs`).
    pub(crate) pays: crate::r4707_pay_costs::PaysFor,
}

/// The name `Caps` gives a cost part, for the parts the engine does not pay.
const fn unpaid(item: &CostItem) -> &'static str {
    match item {
        CostItem::Mana(_) => "Cost.Mana",
        CostItem::Tap => "Cost.Tap",
        CostItem::Untap => "Cost.Untap",
        CostItem::PayLife(_) => "Cost.PayLife",
        CostItem::SacrificeSelf => "Cost.SacrificeSelf",
        CostItem::ExileSelf => "Cost.ExileSelf",
        CostItem::DiscardSelf => "Cost.DiscardSelf",
        CostItem::Sacrifice { .. } => "Cost.Sacrifice",
        CostItem::Discard { .. } => "Cost.Discard",
        CostItem::PayEnergy(_) => "Cost.PayEnergy",
        CostItem::SpendCounters { .. } => "Cost.SpendCounters",
        CostItem::Mill(_) => "Cost.Mill",
        CostItem::Draw(_) => "Cost.Draw",
        CostItem::DiscardRandom(_) => "Cost.DiscardRandom",
        CostItem::DamageToYou(_) => "Cost.DamageToYou",
        CostItem::OthersGainLife(_) => "Cost.OthersGainLife",
        CostItem::OpponentGainsLife(_) => "Cost.OpponentGainsLife",
        CostItem::GetPoison(_) => "Cost.GetPoison",
        CostItem::Unattach => "Cost.Unattach",
        CostItem::R110RevealChosen => "Cost.R110RevealChosen",
        CostItem::R110ControllerDraws(_) => "Cost.R110ControllerDraws",
        CostItem::ExileTop(_) => "Cost.ExileTop",
        CostItem::CollectEvidence(_) => "Cost.CollectEvidence",
        CostItem::R6702CollectEvidenceX => "Cost.R6702CollectEvidenceX",
        CostItem::R6702SacrificeUpTo { .. } => "Cost.R6702SacrificeUpTo",
        CostItem::R6702ExileTotalX { .. } => "Cost.R6702ExileTotalX",
        CostItem::ExileCardTypes(_) => "Cost.ExileCardTypes",
        CostItem::ExileTotalValue { .. } => "Cost.ExileTotalValue",
        CostItem::GenericOf(_) => "Cost.GenericOf",
        CostItem::Blight(_) => "Cost.Blight",
        CostItem::Behold { .. } => "Cost.Behold",
        CostItem::R6012ChooseOrExiled { .. } => "Cost.R6012ChooseOrExiled",
        CostItem::Lc4UnattachFrom { .. } => "Cost.Lc4UnattachFrom",
        CostItem::ToLibrary { .. } => "Cost.ToLibrary",
        CostItem::Forage => "Cost.Forage",
        CostItem::Craft { .. } => "Cost.Craft",
        CostItem::Waterbend(_) => "Cost.Waterbend",
        CostItem::CreaturesHelpPay(_) => "Cost.CreaturesHelpPay",
        CostItem::ExiledToGraveyard { .. } => "Cost.ExiledToGraveyard",
        CostItem::RemoveCounters { .. } => "Cost.RemoveCounters",
        CostItem::PutCounters { .. } => "Cost.PutCounters",
        CostItem::UntapPermanents { .. } => "Cost.UntapPermanents",
        CostItem::Exert => "Cost.Exert",
        CostItem::OwnManaCost => "Cost.OwnManaCost",
        CostItem::ManaCostOf(_) => "Cost.ManaCostOf",
        CostItem::OwnManaValue => "Cost.OwnManaValue",
        CostItem::OwnManaCostLess(_) => "Cost.OwnManaCostLess",
        CostItem::RemoveCountersAmong { .. } => "Cost.RemoveCountersAmong",
        CostItem::TapPermanents { .. } => "Cost.TapPermanents",
        CostItem::Clread23TapAlike { .. } => "Cost.Clread23TapAlike",
        CostItem::TapPower { .. } => "Cost.TapPower",
        CostItem::ExileFromGraveyard { .. } => "Cost.ExileFromGraveyard",
        CostItem::R112ExileFromOneGraveyard { .. } => "Cost.R112ExileFromOneGraveyard",
        CostItem::R113BottomFromOneGraveyard { .. } => "Cost.R113BottomFromOneGraveyard",
        CostItem::ReturnToHand { .. } => "Cost.ReturnToHand",
        CostItem::ExilePermanents { .. } => "Cost.ExilePermanents",
        CostItem::ExileSpell { .. } => "Cost.ExileSpell",
        CostItem::ExileFromHand { .. } => "Cost.ExileFromHand",
        CostItem::RevealFromHand { .. } => "Cost.RevealFromHand",
        CostItem::AlikeFromHand { .. } => "Cost.AlikeFromHand",
        CostItem::OneOf(_) => "Cost.OneOf",
        CostItem::Changed { .. } => "Cost.Changed",
        CostItem::XAtLeast(_) => "Cost.XAtLeast",
        CostItem::XColor(_) => "Cost.XColor",
        CostItem::R113XHybrid(..) => "Cost.R113XHybrid",
        CostItem::R112XOneEachColor => "Cost.R112XOneEachColor",
        CostItem::ChosenColorOnly => "Cost.ChosenColorOnly",
        CostItem::XAtMost(_) => "Cost.XAtMost",
        CostItem::XIs(_) => "Cost.XIs",
        CostItem::R121XIsPerOpponent(_) => "Cost.R121XIsPerOpponent",
        CostItem::R110ChooseNumber { .. } => "Cost.R110ChooseNumber",
        CostItem::R114RollDie(_) => "Cost.R114RollDie",
        CostItem::R110Choose(_) => "Cost.R110Choose",
    }
}

/// Whether the amount, or an amount it is worked out from (twice X, half of X), passes `test`.
fn any_part(amount: &Amount, test: &impl Fn(&Amount) -> bool) -> bool {
    test(amount)
        || match amount {
            Amount::Sum(parts) | Amount::Product(parts) => {
                parts.iter().any(|part| any_part(part, test))
            }
            Amount::Times { of, .. }
            | Amount::Half { of, .. }
            | Amount::AtMost { of, .. }
            | Amount::EvenShare(of) => any_part(of, test),
            Amount::Quotient { of, by, .. } | Amount::Difference(of, by) => {
                any_part(of, test) || any_part(by, test)
            }
            _ => false,
        }
}

/// Whether the amount is worked out from X (twice X, half of X), which no value stands for before X is announced.
pub(crate) fn builds_on_x(amount: &Amount) -> bool {
    any_part(amount, &|part| matches!(part, Amount::X))
}

/// Whether the amount counts the colors of the commanders of players none of whom has a commander: that number is
/// undefined, and a cost that refers to it is unpayable (CR 903.4f). An effect counts it as 0.
fn r9034f_undefined(scope: &Scope<'_>, amount: &Amount) -> bool {
    any_part(amount, &|part| {
        matches!(part, Amount::CommanderColors(who) if !scope.players(who).is_ok_and(|players| {
            players
                .iter()
                .any(|player| crate::commanders::r9034f_has_commander(scope.state, *player))
        }))
    })
}

/// Whether a part of `cost`, paid by `player` for `source`, counts a number that is undefined (CR 903.4f): no
/// payment makes it, so the ability is not offered.
pub(crate) fn r9034f_unpayable(
    cost: &Cost,
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
) -> bool {
    let Some(object) = state.object(source) else {
        return false;
    };
    let scope = Scope::announcing(state, player, object.reference());
    cost.0.clone().iter_mut().any(|item| {
        item.amount_mut()
            .is_some_and(|amount| r9034f_undefined(&scope, amount))
    })
}

/// `cost` with each part that counts something other than a fixed number or X counted now, for `player` paying it for
/// `source` as it is announced ("Sacrifice a creature for each opponent", "sacrifice half the lands you control, rounded
/// up", "remove all aim counters from Hankyu" of an ability the permanent `granter` gives); a part built on X is left to the X
/// announced.
pub(crate) fn settled(
    cost: &Cost,
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    granter: Option<ObjectId>,
) -> Cost {
    let mut settled = cost.clone();
    if let Some(object) = state.object(source) {
        let scope = Scope {
            granter,
            ..Scope::announcing(state, player, object.reference())
        };
        for item in &mut settled.0 {
            // A part that takes all of a kind ("discard your hand") is paid whole, never as a count read now.
            if crate::parts::whole_part(item).is_some() {
                continue;
            }
            let Some(amount) = item.amount_mut() else {
                continue;
            };
            // An amount built on X has no value before X is announced: left as it is, the engine refuses to pay it
            // rather than count it as 0 and make the part free. So is an amount that is undefined (CR 903.4f).
            if matches!(amount, Amount::Fixed(_) | Amount::X)
                || builds_on_x(amount)
                || r9034f_undefined(&scope, amount)
            {
                continue;
            }
            if let Ok(number) = scope.amount(amount)
                && let Ok(number) = i32::try_from(number)
            {
                *amount = Amount::Fixed(number);
            }
        }
    }
    settled
}

impl Price {
    /// The mana an activation takes more for each number of symbols paid with life (`clphyr_life`), where `total` makes the
    /// mana of a price with the changes in play.
    pub(crate) fn clphyr_more(
        &self,
        state: &GameState,
        total: impl Fn(&Price) -> Option<ManaCost>,
    ) -> Vec<u32> {
        let Some(mana) = self.mana.as_ref().filter(|_| state.possible.costs) else {
            return Vec::new();
        };
        crate::clphyr_life::more(mana, mana.life_symbols(), |mana| {
            let price = Price {
                mana: Some(mana),
                ..self.clone()
            };
            total(&price).unwrap_or(ManaCost::ZERO)
        })
    }

    /// Whether paying it sacrifices a permanent.
    pub(crate) fn ce6_sacrifices(&self) -> bool {
        fn sacrifices(part: &Part) -> bool {
            match part {
                Part::SacrificeAll(_) => true,
                Part::Pick(pick) => pick.kind == crate::parts::Kind::Sacrifice,
                Part::X(inner) => sacrifices(inner),
                _ => false,
            }
        }
        self.leaves == Leaves::Sacrificed || self.parts.iter().any(sacrifices)
    }

    /// How much of the mana the helpers may pay with `x` announced (CR 701.67b); any amount while an `{X}` is not.
    pub(crate) fn helped_most(&self, x: Option<u32>) -> Option<u32> {
        match (self.waterbend_x, x) {
            (0, _) => Some(self.waterbend),
            (symbols, Some(x)) => Some(self.waterbend.saturating_add(symbols.saturating_mul(x))),
            (_, None) => None,
        }
    }

    /// Whether artifacts and creatures may tap to pay part of the mana: a waterbend part is in the cost.
    pub(crate) fn has_waterbend(&self) -> bool {
        self.waterbend > 0 || self.waterbend_x > 0
    }

    /// The price of a cost paid in the middle of a resolution, or the name of the first part the engine does not pay:
    /// another kind of cost, a part that needs the announcement of an ability to pick what it takes, an `{X}`
    /// (`Cost.Mana.X`; no announcement chooses it there) or a second way to lose the source.
    pub(crate) fn of(cost: &Cost) -> Result<Price, &'static str> {
        let price = Price::announced(cost)?;
        if let Some(part) = price.parts.first() {
            return Err(part.name());
        }
        // Only an activated ability untaps its source as a cost.
        if price.untap {
            return Err("Cost.Untap");
        }
        if price.x > 0 {
            return Err("Cost.Mana.X");
        }
        if !price.changes.is_empty() {
            return Err("Cost.Changed");
        }
        Ok(price)
    }

    /// [`Self::announced`] for the cost of an ability `player` activates from `source`: a part that counts something other
    /// than a fixed number or X ("Sacrifice a creature for each opponent") counts it as the ability is announced.
    pub(crate) fn announced_in(
        cost: &Cost,
        state: &GameState,
        player: PlayerId,
        source: ObjectId,
        granter: Option<ObjectId>,
    ) -> Result<Price, &'static str> {
        let settled = settled(cost, state, player, source, granter);
        Price::read(&settled, true).map(|price| Price { granter, ..price })
    }

    /// The price of the cost of an ability as it is announced, with the `{X}` it holds counted for the announcement
    /// to ask; the name of the first part the engine does not pay otherwise.
    pub(crate) fn announced(cost: &Cost) -> Result<Price, &'static str> {
        Price::read(cost, false)
    }

    /// [`Self::announced`] for a cost whose waterbend part the creatures and artifacts of its payer help to pay, as an effect
    /// asks it.
    pub(crate) fn helped(cost: &Cost) -> Result<Price, &'static str> {
        Price::read(cost, true)
    }

    /// [`Self::announced`], with a waterbend part read only where its payer is offered the
    /// creatures and artifacts that help pay it.
    fn read(cost: &Cost, waterbend_ok: bool) -> Result<Price, &'static str> {
        let mut tap = false;
        let mut untap = false;
        let mut leaves = Leaves::Stays;
        let mut symbols = Vec::new();
        let mut mana = false;
        let mut x = 0u32;
        let mut waterbend = 0u32;
        let mut waterbend_x = 0u32;
        let mut helpers = crate::help::Helpers::Waterbend;
        let mut parts = Vec::new();
        let mut x_color = None;
        let mut changes = Vec::new();
        for item in &cost.0 {
            let moves = match item {
                CostItem::SacrificeSelf => Some(Leaves::Sacrificed),
                CostItem::ExileSelf => Some(Leaves::Exiled),
                CostItem::DiscardSelf => Some(Leaves::Discarded),
                _ => None,
            };
            if let Some(moves) = moves {
                if leaves != Leaves::Stays && leaves != moves {
                    return Err(unpaid(item));
                }
                leaves = moves;
                continue;
            }
            match item {
                CostItem::Tap => tap = true,
                CostItem::Untap => untap = true,
                CostItem::Changed { .. } => changes.push(item.clone()),
                // The least X is read where X is announced (`announce/x.rs`), the most where an effect asks the payment
                // (`resolve/prim/w6c_pay_x.rs`); "spend only mana of the chosen color" where the total of an activation
                // is worked out (`chosen_color_only`).
                CostItem::XAtLeast(_)
                | CostItem::XAtMost(_)
                | CostItem::XIs(_)
                | CostItem::R121XIsPerOpponent(_)
                // A die rolled as a cost is rolled as the activation is logged (`cast::r114_cost_roll`).
                | CostItem::R114RollDie(_)
                | CostItem::R110ChooseNumber { .. }
                | CostItem::R110Choose(_)
                | CostItem::ChosenColorOnly
                | CostItem::R112XOneEachColor => {}
                CostItem::XColor(color) => x_color = Some(ManaSymbol::Colored(*color)),
                CostItem::R113XHybrid(one, other) => {
                    x_color = Some(ManaSymbol::Hybrid(*one, *other));
                }
                CostItem::Waterbend(_) if !waterbend_ok => return Err(unpaid(item)),
                CostItem::Waterbend(Amount::X) => {
                    mana = true;
                    x = x.saturating_add(1);
                    waterbend_x = waterbend_x.saturating_add(1);
                }
                CostItem::Waterbend(Amount::Fixed(number)) => {
                    let number = u32::try_from(*number).unwrap_or(0);
                    mana = true;
                    waterbend = waterbend.saturating_add(number);
                    symbols.push(ManaSymbol::Generic(number));
                }
                CostItem::CreaturesHelpPay(Amount::Fixed(number)) if waterbend_ok => {
                    let number = u32::try_from(*number).unwrap_or(0);
                    mana = true;
                    helpers = crate::help::Helpers::Creatures;
                    waterbend = waterbend.saturating_add(number);
                    symbols.push(ManaSymbol::Generic(number));
                }
                CostItem::Waterbend(_) | CostItem::CreaturesHelpPay(_) => return Err(unpaid(item)),
                CostItem::Mana(part) => {
                    mana = true;
                    x = x.saturating_add(u32::from(part.x()));
                    symbols.extend_from_slice(part.rest().symbols());
                }
                other => match Part::read(other)? {
                    Some(part) => parts.push(part),
                    None => return Err(unpaid(other)),
                },
            }
        }
        Ok(Price {
            tap,
            untap,
            leaves,
            mana: mana.then(|| ManaCost::from_symbols(symbols)),
            x,
            x_color,
            waterbend,
            waterbend_x,
            helpers,
            parts,
            casting: false,
            changes,
            granter: None,
            pays: crate::r4707_pay_costs::PaysFor::Cost,
        })
    }

    /// The parts a spell pays besides its mana as it is cast: those of the way it is cast and of its optional costs.
    pub(crate) fn casting(parts: Vec<Part>) -> Price {
        Price {
            parts,
            casting: true,
            ..Price::default()
        }
    }

    /// The price with every counted part taking the X announced; X is 0 for an ability that announces none.
    pub(crate) fn at(&self, x: u32) -> Price {
        Price {
            parts: self.parts.iter().map(|part| part.at(x)).collect(),
            ..self.clone()
        }
    }

    /// [`Self::at`] with a part that picks by X ("a red card with mana value X") kept as it is: what the mana sources
    /// leave out is judged for some X, and which values of X can be announced is the announcement's business (`x.rs`).
    pub(crate) fn r301_at_keeping_x_picks(&self, x: u32) -> Price {
        Price {
            parts: self
                .parts
                .iter()
                .map(|part| {
                    if part.r301_picks_by_x() {
                        part.clone()
                    } else {
                        part.at(x)
                    }
                })
                .collect(),
            ..self.clone()
        }
    }

    /// Whether some part takes the X announced with the ability.
    pub(crate) fn counted(&self) -> bool {
        self.parts.iter().any(Part::is_counted)
    }

    /// Whether paying moves the source out of the zone it is in.
    pub(crate) fn moves_source(&self) -> bool {
        self.leaves != Leaves::Stays
    }

    /// The objects the pick of `part` cannot take: the source when the price already loses it, or taps it and the part
    /// taps permanents, and what `picked` holds, the picks made for the parts before.
    pub(crate) fn barred(
        &self,
        part: &Part,
        source: ObjectId,
        picked: &[Vec<ObjectId>],
    ) -> Vec<ObjectId> {
        let mut barred: Vec<ObjectId> = picked.iter().flatten().copied().collect();
        // A source the price untaps is untapped by its own symbol, so no other part takes it.
        if self.casting || self.moves_source() || self.untap || (self.tap && part.taps()) {
            barred.push(source);
        }
        barred
    }

    /// The objects the player would give for every part of the price beyond mana (CR 118.3), or `None` when some part
    /// cannot be paid now: each part takes what is left of the objects the parts before it would take, or what they can do
    /// without, and leaves the permanents that make mana for the mana as far as it can.
    pub(crate) fn claimed(
        &self,
        state: &GameState,
        player: PlayerId,
        source: ObjectId,
    ) -> Option<Vec<ObjectId>> {
        self.claimed_leaving(state, player, source, &[])
    }

    /// [`Self::claimed`] that leaves the objects in `leave` (the creatures, artifacts and cards that help pay) as far
    /// as it can, as it does the permanents that make mana.
    pub(crate) fn claimed_leaving(
        &self,
        state: &GameState,
        player: PlayerId,
        source: ObjectId,
        leave: &[ObjectId],
    ) -> Option<Vec<ObjectId>> {
        self.r5506_claimed_parts(state, player, source, leave)
            .map(|taken| taken.into_iter().flatten().collect())
    }

    /// [`Self::claimed_leaving`] part by part: what each part of the price would take, in order.
    pub(crate) fn r5506_claimed_parts(
        &self,
        state: &GameState,
        player: PlayerId,
        source: ObjectId,
        leave: &[ObjectId],
    ) -> Option<Vec<Vec<ObjectId>>> {
        // A price of mana alone takes no object, and the mana sources need not be read.
        if self.parts.is_empty() {
            return Some(Vec::new());
        }
        let mut spare: Vec<ObjectId> = mana_options(state, player)
            .iter()
            .map(|option| option.source.object)
            .collect();
        spare.extend_from_slice(leave);
        let mut taken: Vec<Vec<ObjectId>> = Vec::new();
        for part in &self.parts {
            let barred = self.barred(part, source, &taken);
            let owner = Payer {
                state,
                player,
                source,
                barred: &barred,
                granter: self.granter,
                pays: self.pays,
            };
            match part.payable(&owner, &spare) {
                Some(found) => taken.push(found),
                None => return self.shared_out((state, player, source), &spare),
            }
        }
        Some(taken)
    }

    /// The energy the parts of the price pay.
    pub(crate) fn energy(&self) -> u32 {
        self.parts
            .iter()
            .map(|part| match part {
                Part::Energy(amount) => *amount,
                _ => 0,
            })
            .sum()
    }

    /// The life the parts of the price pay.
    pub(crate) fn life(&self) -> u32 {
        self.parts
            .iter()
            .map(|part| match part {
                Part::Life(amount) => *amount,
                _ => 0,
            })
            .sum()
    }

    /// The mana abilities `player` may tap to pay the mana of an ability of `source`: the source itself is not one of
    /// them when its `{T}` is part of the cost, since a permanent is tapped once, or when it is sacrificed, exiled or
    /// discarded for it, since it is gone by the time the mana is paid.
    pub(crate) fn sources(
        &self,
        state: &GameState,
        player: PlayerId,
        source: ObjectId,
    ) -> Vec<ManaOption> {
        let mut sources = mana_options(state, player);
        if self.tap || self.moves_source() {
            crate::mana_takes::leave(&mut sources, &[source]);
        }
        // The energy the other parts of the price pay is not there for the mana abilities.
        reserve_energy(&mut sources, self.energy());
        sources
    }
}

/// `mana` with `amount` more mana paid for X (CR 107.3): generic, or of `color` for "Spend only black mana on X".
pub(crate) fn with_x(mana: ManaCost, amount: u32, color: Option<ManaSymbol>) -> ManaCost {
    match color {
        None => mana.with(ManaSymbol::Generic(amount)),
        Some(symbol) => (0..amount).fold(mana, |mana, _| mana.with(symbol)),
    }
}

/// `mana` paid only with mana of the color `source` chose ("Spend only mana of the chosen color to activate this
/// ability"): each generic mana becomes a symbol of that color and a hybrid symbol with that color its half of it; `None`
/// when no color is chosen or a symbol can't be paid with mana of that color. `mana` as it is when `cost` has no such
/// part.
pub(crate) fn chosen_color_only(
    state: &GameState,
    source: ObjectId,
    cost: &Cost,
    mana: ManaCost,
) -> Option<ManaCost> {
    if !cost.0.contains(&CostItem::ChosenColorOnly) {
        return Some(mana);
    }
    let color = match state
        .object(source)
        .and_then(crate::object::GameObject::permanent)
        .and_then(crate::object::PermanentState::chosen)
    {
        Some(crate::object::Chosen::Color(color)) => *color,
        _ => return None,
    };
    mana.symbols()
        .iter()
        .try_fold(ManaCost::ZERO, |paid, symbol| {
            let (each, symbol) = match *symbol {
                ManaSymbol::Generic(count) => (count, ManaSymbol::Colored(color)),
                ManaSymbol::Colored(held) | ManaSymbol::MonoHybrid(held) if held == color => {
                    (1, ManaSymbol::Colored(color))
                }
                ManaSymbol::Hybrid(one, other) if one == color || other == color => {
                    (1, ManaSymbol::Colored(color))
                }
                // Life still pays a Phyrexian symbol; mana that pays it is of its color.
                ManaSymbol::Phyrexian(held)
                | ManaSymbol::MonoHybridPhyrexian(held)
                | ManaSymbol::ColorlessHybridPhyrexian(held)
                    if held == color =>
                {
                    (1, ManaSymbol::Phyrexian(held))
                }
                ManaSymbol::HybridPhyrexian(one, other) if one == color || other == color => {
                    (1, ManaSymbol::Phyrexian(color))
                }
                _ => return None,
            };
            Some((0..each).fold(paid, |paid, _| paid.with(symbol)))
        })
}

/// The color "Spend only black mana on X" asks of the mana paid for X in `cost`, if any.
pub(crate) fn x_color_of(cost: &Cost) -> Option<ManaSymbol> {
    cost.0.iter().find_map(|item| match item {
        CostItem::XColor(color) => Some(ManaSymbol::Colored(*color)),
        CostItem::R113XHybrid(one, other) => Some(ManaSymbol::Hybrid(*one, *other)),
        _ => None,
    })
}

/// The color a spell's "Spend only black mana on X" asks of the mana paid for its X: a part of its required additional
/// costs, which pays nothing itself.
pub(crate) fn spell_x_color(card: &mtg_cards::CardDefinition) -> Option<ManaSymbol> {
    crate::ability_reader::printed_rules(card).find_map(|rule| match &**rule {
        mtg_cards::ability::Ability::AdditionalCost {
            cost,
            required: true,
            ..
        } => x_color_of(cost),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a cost is a price when every part of it is a `{T}` or mana (several mana parts add up), and any other part, or an `{X}`, is refused by the name `Caps` gives it; the mana sources of an ability that taps its source never include the source; life counted by commander colors is unpayable without a commander (CR 903.4f).
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::color::Color;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::state;
    use crate::zones::Zone;

    fn cost(json: &str) -> Cost {
        serde_json::from_str(json).unwrap()
    }

    /// The mana of a price written as text, or none for an empty text.
    fn mana(text: &str) -> Option<ManaCost> {
        (!text.is_empty()).then(|| ManaCost::parse(text).unwrap())
    }

    #[rstest]
    #[case::free("[]", false, false, "")]
    #[case::tapping(r#"["Tap"]"#, true, false, "")]
    #[case::mana("\"{1}{R}\"", false, false, "{1}{R}")]
    #[case::mana_and_tap(r#"[{"Mana":"{2}"},"Tap"]"#, true, false, "{2}")]
    #[case::two_mana_parts_add_up(r#"[{"Mana":"{1}"},{"Mana":"{1}{G}"}]"#, false, false, "{2}{G}")]
    #[case::hybrid(r#""{G/W}{G/W}""#, false, false, "{G/W}{G/W}")]
    #[case::a_clue_pays_mana_and_sacrifices_itself(
        r#"[{"Mana":"{2}"},"SacrificeSelf"]"#,
        false,
        true,
        "{2}"
    )]
    #[case::food_pays_mana_taps_and_sacrifices_itself(
        r#"[{"Mana":"{2}"},"Tap","SacrificeSelf"]"#,
        true,
        true,
        "{2}"
    )]
    #[case::a_treasure_sacrifices_itself_for_nothing_else(
        r#"["Tap","SacrificeSelf"]"#,
        true,
        true,
        ""
    )]
    fn a_cost_of_tapping_sacrificing_the_source_and_mana_is_a_price(
        #[case] json: &str,
        #[case] tap: bool,
        #[case] sacrifice: bool,
        #[case] expected: &str,
    ) {
        assert_eq!(
            Price::of(&cost(json)),
            Ok(Price {
                tap,
                untap: false,
                leaves: if sacrifice {
                    Leaves::Sacrificed
                } else {
                    Leaves::Stays
                },
                mana: mana(expected),
                x: 0,
                x_color: None,
                waterbend: 0,
                waterbend_x: 0,
                helpers: crate::help::Helpers::Waterbend,
                parts: Vec::new(),
                casting: false,
                pays: crate::r4707_pay_costs::PaysFor::Cost,
                changes: Vec::new(),
                granter: None,
            })
        );
    }

    #[rstest]
    #[case::exiling_the_source(
        r#"[{"Mana":"{3}{G}{G}"},"ExileSelf"]"#,
        Leaves::Exiled,
        "{3}{G}{G}"
    )]
    #[case::exiling_the_source_for_free(r#"["ExileSelf"]"#, Leaves::Exiled, "")]
    #[case::discarding_the_source(
        r#"[{"Mana":"{U/R}{U/R}"},"DiscardSelf"]"#,
        Leaves::Discarded,
        "{U/R}{U/R}"
    )]
    fn a_cost_that_exiles_or_discards_the_source_is_a_price(
        #[case] json: &str,
        #[case] leaves: Leaves,
        #[case] expected: &str,
    ) {
        let price = Price::of(&cost(json)).unwrap();
        assert!(price.moves_source() && !price.tap);
        assert_eq!((price.leaves, price.mana), (leaves, mana(expected)));
    }

    #[test]
    fn a_source_cannot_be_lost_in_two_ways() {
        assert_eq!(
            Price::of(&cost(r#"["SacrificeSelf","ExileSelf"]"#)),
            Err("Cost.ExileSelf")
        );
        assert_eq!(
            Price::of(&cost(r#"["ExileSelf","ExileSelf"]"#)).map(|price| price.leaves),
            Ok(Leaves::Exiled)
        );
    }

    #[rstest]
    #[case::life(r#"[{"Mana":"{1}"},{"PayLife":2}]"#, "Cost.PayLife")]
    #[case::sacrificing_another_permanent(
        r#"[{"Mana":"{2}"},{"Sacrifice":{"filter":[]}}]"#,
        "Cost.Sacrifice"
    )]
    #[case::sacrificing(r#"[{"Sacrifice":{"filter":[]}}]"#, "Cost.Sacrifice")]
    #[case::discarding(r#"[{"Discard":{}}]"#, "Cost.Discard")]
    #[case::untapping(r#"["Untap"]"#, "Cost.Untap")]
    #[case::energy(r#"[{"PayEnergy":1}]"#, "Cost.PayEnergy")]
    #[case::removing_counters(
        r#"["Tap",{"RemoveCounters":{"counter":"charge"}}]"#,
        "Cost.RemoveCounters"
    )]
    #[case::tapping_other_permanents(
        r#"[{"TapPermanents":{"filter":[{"Type":"Creature"}]}}]"#,
        "Cost.TapPermanents"
    )]
    #[case::exiling_from_a_graveyard(
        r#"[{"ExileFromGraveyard":{"filter":[],"count":2}}]"#,
        "Cost.ExileFromGraveyard"
    )]
    #[case::returning_to_a_hand(
        r#"[{"ReturnToHand":{"filter":[{"Type":"Land"}]}}]"#,
        "Cost.ReturnToHand"
    )]
    #[case::x(r#""{X}{R}""#, "Cost.Mana.X")]
    fn a_part_the_engine_does_not_pay_is_named(#[case] json: &str, #[case] name: &str) {
        assert_eq!(Price::of(&cost(json)), Err(name));
    }

    fn forest() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::basic_land(Some(Color::Green)))
    }

    #[test]
    fn the_source_of_an_ability_that_taps_it_is_not_one_of_the_sources_of_its_mana() {
        let game = state(vec![vec![], vec![]], vec![vec![forest(), forest()], vec![]]);
        let rock = game.zone(Zone::Battlefield)[0];
        let sources = |price: &Price| -> Vec<ObjectId> {
            price
                .sources(&game, PlayerId(0), rock)
                .iter()
                .map(|option| option.source.object)
                .collect()
        };
        let tapping = Price::of(&cost(r#"[{"Mana":"{1}"},"Tap"]"#)).unwrap();
        let not_tapping = Price::of(&cost(r#""{1}""#)).unwrap();
        assert_eq!(sources(&not_tapping).len(), 2);
        assert_eq!(sources(&tapping).len(), 1);
        assert!(!sources(&tapping).contains(&rock));
    }

    #[rstest]
    #[case::sacrificed(r#"[{"Mana":"{1}"},"SacrificeSelf"]"#)]
    #[case::exiled(r#"[{"Mana":"{1}"},"ExileSelf"]"#)]
    #[case::discarded(r#"[{"Mana":"{1}"},"DiscardSelf"]"#)]
    fn the_source_of_an_ability_that_moves_it_is_not_one_of_the_sources_of_its_mana_either(
        #[case] json: &str,
    ) {
        let game = state(vec![vec![], vec![]], vec![vec![forest(), forest()], vec![]]);
        let rock = game.zone(Zone::Battlefield)[0];
        let price = Price::of(&cost(json)).unwrap();
        let sources: Vec<ObjectId> = price
            .sources(&game, PlayerId(0), rock)
            .iter()
            .map(|option| option.source.object)
            .collect();
        assert_eq!(sources.len(), 1);
        assert!(!sources.contains(&rock));
    }

    #[rstest]
    #[case::twice_x(r#"[{"PayLife":{"Times":{"by":2,"of":"X"}}}]"#, false)]
    #[case::x_and_one(r#"[{"PayEnergy":{"Sum":["X",1]}}]"#, false)]
    #[case::half_of_x(r#"[{"Mill":{"Half":{"of":"X","up":true}}}]"#, false)]
    #[case::plain_x(r#"[{"PayLife":"X"}]"#, true)]
    #[case::a_count_settled_on_announcing(
        r#"[{"PayLife":{"Counters":{"on":"This","counter":"charge"}}}]"#,
        true
    )]
    fn an_amount_built_on_x_is_refused_not_settled_to_nothing(
        #[case] json: &str,
        #[case] priced: bool,
    ) {
        let game = state(vec![vec![], vec![]], vec![vec![], vec![]]);
        let cost = cost(json);
        let result = Price::announced_in(&cost, &game, PlayerId(0), ObjectId(0), None);
        assert_eq!(result.is_ok(), priced, "{result:?}");
    }

    /// A commander of the mana cost `cost`.
    fn leader(cost: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Leader")
                .with_type(mtg_core::card::CardType::Creature)
                .with_mana_cost(ManaCost::parse(cost).unwrap())
                .with_power_toughness(2, 2),
        )
    }

    #[rstest]
    #[case::no_commander_at_the_table(vec![], None)]
    #[case::only_another_seat_has_one(vec![vec![], vec![leader("{W}{U}")]], None)]
    #[case::a_colorless_commander_costs_nothing(vec![vec![leader("{3}")], vec![]], Some(0))]
    #[case::two_colors(vec![vec![leader("{W}{U}")], vec![]], Some(2))]
    #[case::partners_add_up(vec![vec![leader("{W}"), leader("{B}{R}")], vec![]], Some(3))]
    fn life_counted_by_commander_colors_cannot_be_paid_without_a_commander(
        #[case] commanders: Vec<Vec<Arc<CardDefinition>>>,
        #[case] life: Option<u32>,
    ) {
        let mut setup = crate::fixtures::setup(vec![vec![], vec![]], vec![vec![forest()], vec![]]);
        if !commanders.is_empty() {
            setup.format = Arc::new(crate::format::Commander);
            setup = setup.with_commanders(commanders);
        }
        let game = GameState::from_setup(&setup).unwrap();
        let land = game.zone(Zone::Battlefield)[0];
        let cost = cost(r#"[{"Mana":"{3}"},"Tap",{"PayLife":{"CommanderColors":"You"}}]"#);
        assert_eq!(
            r9034f_unpayable(&cost, &game, PlayerId(0), land),
            life.is_none()
        );
        let price = Price::announced_in(&cost, &game, PlayerId(0), land, None);
        assert_eq!(price.map(|price| price.life()).ok(), life);
    }
}
