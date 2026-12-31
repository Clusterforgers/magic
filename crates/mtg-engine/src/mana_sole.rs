//! Whether a payment can be made in one way only, so there is nothing to ask (`docs/engine.md`, Paying): every set of
//! sources that pays taps the same kinds of plain land and plain artifact, and mana that hurts its player (a painland's
//! colors) is needed for none of it. In doubt it is asked.

use mtg_core::card::{CardType, CardTypes};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};

use crate::characteristics::{Characteristics, characteristics, controller_of};
use crate::decision::PayOptions;
use crate::help::Help;
use crate::mana::{ManaOption, ManaPool, auto_payment_with};
use crate::object::{GameObject, PermanentState};
use crate::spend::Spend;
use crate::state::GameState;

/// The most sets of kinds of source that are tried; a payment with more is asked.
const MOST_TRIES: usize = 512;

/// The sources that are one kind to the player: the same card with the same mana and nothing on it.
struct Kind {
    name: Option<String>,
    looks: Option<Characteristics>,
    mana: Vec<Vec<ManaType>>,
    /// How many mana one of them adds beyond what it costs.
    adds: usize,
    /// Using one costs mana (a Signet), so a set that pays can hold it for its colors alone.
    costly: bool,
    /// It has another use and came this turn: a Mutavault that cannot attack yet is not one that can.
    fresh: bool,
    each: Vec<Vec<ManaOption>>,
}

/// Whether `payer` can pay `options` in one way only: with one set of plain sources of the same kinds, from an
/// empty pool, with the same mana left over however it is spent, and no life, help, creature or sacrifice to choose. A
/// painland is such a source for its colorless mana: a set that needs its colors is asked for, and one that could use them in
/// place of another source is another way.
pub(crate) fn pays_one_way(state: &GameState, payer: PlayerId, options: &PayOptions) -> bool {
    let PayOptions {
        cost,
        pool,
        sources,
        spend,
        ..
    } = options;
    let Some(needed) = plain_cost(cost) else {
        return false;
    };
    if needed == 0
        || !pool.is_empty()
        || !options.announced.is_empty()
        || !options.help().is_empty()
    {
        return false;
    }
    let mut kinds: Vec<Kind> = Vec::new();
    // A land that pays for its own ability is tapped by it (Mutavault that becomes a creature), which nobody means.
    let own = options.ability.as_ref().map(|ability| ability.object);
    for source in by_permanent(sources) {
        let itself = source
            .iter()
            .any(|option| Some(option.source.object) == own);
        // A spell that counts the colors spent on it may be worth the life.
        let hurts = source.iter().any(|option| option.only_hurts) && !spend.ce7_wishes.is_empty();
        if !itself && !hurts && is_plain_source(state, &source) {
            add(state, payer, &mut kinds, source);
        } else if helps(&source, cost, spend) {
            return false;
        }
    }
    let mut search = Search {
        kinds: &kinds,
        cost,
        spend,
        needed,
        tries: 0,
        found: 0,
        spills: false,
        hurts: false,
    };
    search.take(0, 0, &mut vec![0; kinds.len()]);
    search.found == 1 && !search.spills && !search.hurts && search.tries <= MOST_TRIES
}

/// How many mana `cost` takes, when each of its symbols takes exactly the mana it stands for and never life.
fn plain_cost(cost: &ManaCost) -> Option<usize> {
    let plain = cost.symbols().iter().all(|symbol| {
        matches!(
            symbol,
            ManaSymbol::Generic(_)
                | ManaSymbol::Colored(_)
                | ManaSymbol::Colorless
                | ManaSymbol::Hybrid(..)
                | ManaSymbol::ColorlessHybrid(_)
                | ManaSymbol::Snow
        )
    });
    plain
        .then(|| usize::try_from(cost.mana_value()).ok())
        .flatten()
}

/// The options of each source object, in the order of the offer.
pub(crate) fn by_permanent(sources: &[ManaOption]) -> Vec<Vec<ManaOption>> {
    let mut all: Vec<(ObjectId, Vec<ManaOption>)> = Vec::new();
    for option in sources {
        let object = option.source.object;
        match all.iter_mut().find(|(id, _)| *id == object) {
            Some((_, options)) => options.push(option.clone()),
            None => all.push((object, vec![option.clone()])),
        }
    }
    all.into_iter().map(|(_, options)| options).collect()
}

/// Whether `source` is a land or an artifact and nothing else, whose every tap adds the same number of mana beyond what it
/// costs, at least one, under the same restriction, and does nothing more but, beside a tap that does not, hurt its
/// player. Another use of it is no choice when nothing else pays; a creature may be wanted to attack or block.
pub(crate) fn is_plain_source(state: &GameState, source: &[ManaOption]) -> bool {
    let Some(first) = source.first() else {
        return false;
    };
    source.iter().any(|option| !option.only_hurts)
        && source.iter().all(|option| {
            !((option.extra && !option.only_hurts)
                || option.gives_up()
                || option.tapless
                || option.repeat)
                && option.life == 0
                && option.energy == 0
                && option.takes.is_empty()
                && gain(option) == gain(first)
                && gain(option) > 0
                && option.only == first.only
                && option.r120_restricted.is_empty()
        })
        && if first.nonland {
            is_mere_artifact(state, first.source.object)
        } else {
            !characteristics(state, first.source.object).is_some_and(|looks| looks.is_creature())
        }
}

/// How many mana a tap adds beyond what it costs.
fn gain(option: &ManaOption) -> usize {
    let price = usize::try_from(option.cost.mana_value()).unwrap_or(usize::MAX);
    option.made().len().saturating_sub(price)
}

/// Whether `id` is an artifact without another card type or a subtype: no creature, Vehicle, Equipment or Treasure, all
/// of which a player may want to keep untapped or as they are.
pub(crate) fn is_mere_artifact(state: &GameState, id: ObjectId) -> bool {
    let only = CardTypes::from_iter([CardType::Artifact]);
    characteristics(state, id).is_some_and(|looks| looks.types == only && looks.subtypes.is_empty())
        && state.object(id).is_some_and(|object| {
            object
                .card()
                .faces
                .iter()
                .all(|face| face.subtypes.is_empty())
        })
}

/// Whether a source that is not plain could pay a part of `cost`, which would make it a choice.
pub(crate) fn helps(source: &[ManaOption], cost: &ManaCost, spend: &Spend) -> bool {
    source.iter().any(ManaOption::is_costly)
        || cost.symbols().iter().any(|symbol| {
            let one = match symbol {
                ManaSymbol::Generic(0) => return false,
                ManaSymbol::Generic(_) => ManaSymbol::Generic(1),
                other => *other,
            };
            // Life counts too: a source that pays life is a choice.
            pays(&ManaCost::from_symbols([one]), source, i32::MAX, spend)
        })
}

fn pays(cost: &ManaCost, sources: &[ManaOption], life: i32, spend: &Spend) -> bool {
    auto_payment_with(cost, &ManaPool::default(), sources, Help::NONE, life, spend).is_some()
}

/// Puts `source` with its kind, or alone when it carries something or is another player's.
fn add(state: &GameState, payer: PlayerId, kinds: &mut Vec<Kind>, source: Vec<ManaOption>) {
    let Some((id, adds)) = source
        .first()
        .map(|option| (option.source.object, gain(option)))
    else {
        return;
    };
    let bare = state
        .object(id)
        .and_then(GameObject::permanent)
        .is_some_and(|permanent| permanent.counters().next().is_none())
        && state.attachments_of(id).is_empty()
        && controller_of(state, id) == Some(payer);
    let name = state.name_of(id).filter(|_| bare);
    let looks = characteristics(state, id).filter(|_| name.is_some());
    let costly = source.iter().any(ManaOption::is_costly);
    let fresh = source.iter().any(|option| option.other_use)
        && state
            .object(id)
            .and_then(GameObject::permanent)
            .is_some_and(PermanentState::summoning_sick);
    let mut mana: Vec<Vec<ManaType>> = source.iter().map(ManaOption::made).collect();
    mana.sort_unstable();
    let same = kinds.iter_mut().find(|kind| {
        name.is_some()
            && kind.name == name
            && kind.looks == looks
            && kind.mana == mana
            && kind.fresh == fresh
    });
    match same {
        Some(kind) => kind.each.push(source),
        None => kinds.push(Kind {
            name,
            looks,
            mana,
            adds,
            costly,
            fresh,
            each: vec![source],
        }),
    }
}

/// The search over how many sources of each kind are tapped; it stops at the second set that pays.
struct Search<'a> {
    kinds: &'a [Kind],
    cost: &'a ManaCost,
    spend: &'a Spend,
    needed: usize,
    tries: usize,
    found: usize,
    /// A set that pays leaves mana over, and which mana that is can differ.
    spills: bool,
    /// A set that pays does so only with mana that hurts its player.
    hurts: bool,
}

impl Search<'_> {
    /// Tries every set with sources of the kinds from `at` on beside those in `taken`, which add `made` mana.
    fn take(&mut self, at: usize, made: usize, taken: &mut Vec<usize>) {
        if self.found > 1 || self.tries > MOST_TRIES {
            return;
        }
        if made >= self.needed {
            self.tries += 1;
            if self.taps(taken) {
                // Any more would be tapped for nothing.
                if self.needs_all(taken) {
                    self.found += 1;
                    self.spills |= made > self.needed && !self.leaves_the_same(taken);
                    self.hurts |= !self.pays_unhurt(taken);
                }
                return;
            }
        }
        let left: usize = self.kinds[at..]
            .iter()
            .map(|kind| kind.each.len() * kind.adds)
            .sum();
        // Each source of a set pays at least one mana, so none holds more sources than the cost takes mana, but for those
        // that turn mana into other colors.
        let costly: usize = self
            .kinds
            .iter()
            .filter(|kind| kind.costly)
            .map(|kind| kind.each.len())
            .sum();
        let room = (self.needed + costly).saturating_sub(taken.iter().sum::<usize>());
        if room == 0 || made + left < self.needed {
            return;
        }
        for (next, kind) in self.kinds.iter().enumerate().skip(at) {
            for count in 1..=kind.each.len().min(room) {
                taken[next] = count;
                self.take(next + 1, made + count * kind.adds, taken);
            }
            taken[next] = 0;
        }
    }

    /// Whether the sources in `taken` pay the cost, whatever their mana does to the player.
    fn taps(&self, taken: &[usize]) -> bool {
        pays(self.cost, &self.options(taken), 0, self.spend)
    }

    /// Whether they pay it without a tap that hurts the player.
    fn pays_unhurt(&self, taken: &[usize]) -> bool {
        let mut plain = self.options(taken);
        plain.retain(|option| !option.only_hurts);
        pays(self.cost, &plain, 0, self.spend)
    }

    fn options(&self, taken: &[usize]) -> Vec<ManaOption> {
        self.kinds
            .iter()
            .zip(taken)
            .flat_map(|(kind, &count)| kind.each[..count].iter().flatten().cloned())
            .collect()
    }

    /// Whether the mana the sources in `taken` leave over is the same however the cost is paid: each adds one fixed mana
    /// that may be spent on anything, and only one part of it can be left out.
    fn leaves_the_same(&self, taken: &[usize]) -> bool {
        let mut made = [0_usize; 6];
        for (kind, &count) in self
            .kinds
            .iter()
            .zip(taken)
            .filter(|(_, count)| **count > 0)
        {
            let fixed = kind.mana.iter().all(|mana| *mana == kind.mana[0]);
            let free = kind.each[0].iter().all(|option| option.only.is_empty());
            if kind.costly || !fixed || !free {
                return false;
            }
            for mana in &kind.mana[0] {
                made[mana.index()] += count;
            }
        }
        let over = made.iter().sum::<usize>().saturating_sub(self.needed);
        self.ways_to_leave(&mut made, 0, over) == 1
    }

    /// In how many ways `over` mana of the types from `at` on can be left out of `made` so that the rest pays; it stops
    /// counting at two.
    fn ways_to_leave(&self, made: &mut [usize; 6], at: usize, over: usize) -> usize {
        if over == 0 {
            let mut pool = ManaPool::default();
            for (mana, &count) in ManaType::ALL.iter().zip(made.iter()) {
                (0..count).for_each(|_| pool.add(*mana));
            }
            let rest = auto_payment_with(self.cost, &pool, &[], Help::NONE, 0, self.spend);
            return usize::from(rest.is_some());
        }
        let mut ways = 0;
        for next in at..made.len() {
            for left in 1..=made[next].min(over) {
                made[next] -= left;
                ways += self.ways_to_leave(made, next + 1, over - left);
                made[next] += left;
                if ways > 1 {
                    return ways;
                }
            }
        }
        ways
    }

    /// Whether no source in `taken`, which pay the cost, can be left out.
    fn needs_all(&self, taken: &[usize]) -> bool {
        (0..taken.len()).filter(|&at| taken[at] > 0).all(|at| {
            let mut fewer = taken.to_vec();
            fewer[at] -= 1;
            !self.taps(&fewer)
        })
    }
}
