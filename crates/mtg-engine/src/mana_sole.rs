//! Whether a payment can be made in one way only, so there is nothing to ask (`docs/engine.md`, Paying): every set of
//! sources that pays taps the same kinds of plain land. In doubt it is asked.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};

use crate::characteristics::{Characteristics, characteristics, controller_of};
use crate::decision::PayOptions;
use crate::help::Help;
use crate::mana::{ManaOption, ManaPool, auto_payment_with};
use crate::mana_plain::is_plain;
use crate::object::GameObject;
use crate::spend::Spend;
use crate::state::GameState;

/// The most sets of kinds of land that are tried; a payment with more is asked.
const MOST_TRIES: usize = 512;

/// The lands that are one kind to the player: the same card with the same mana and nothing on it.
struct Kind {
    name: Option<String>,
    looks: Option<Characteristics>,
    mana: Vec<ManaType>,
    lands: Vec<Vec<ManaOption>>,
}

/// Whether `payer` can pay `options` in one way only: with one set of plain lands of the same kinds, none of which has
/// another use, from an empty pool, and with no life, help, creature, artifact, sacrifice or paid ability to choose.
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
    for land in by_permanent(sources) {
        if !land.iter().all(is_plain_land) {
            if helps(&land, cost, spend) {
                return false;
            }
            continue;
        }
        add(state, payer, &mut kinds, land);
    }
    let mut search = Search {
        kinds: &kinds,
        cost,
        spend,
        tries: 0,
        found: 0,
    };
    search.take(0, needed, &mut Vec::new());
    search.found == 1 && search.tries <= MOST_TRIES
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
fn by_permanent(sources: &[ManaOption]) -> Vec<Vec<ManaOption>> {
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

/// Whether `option` taps a land without another use for one mana that may be spent on anything.
fn is_plain_land(option: &ManaOption) -> bool {
    is_plain(option)
        && !option.nonland
        && !option.other_use
        && !option.tapless
        && !option.repeat
        && option.count == 1
        && option.also.is_empty()
        && option.only.is_empty()
        && option.r120_restricted.is_empty()
}

/// Whether a source that is no plain land could pay a part of `cost`, which would make it a choice.
fn helps(source: &[ManaOption], cost: &ManaCost, spend: &Spend) -> bool {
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

/// Puts `land` with its kind, or alone when it carries something or is another player's.
fn add(state: &GameState, payer: PlayerId, kinds: &mut Vec<Kind>, land: Vec<ManaOption>) {
    let Some(id) = land.first().map(|option| option.source.object) else {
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
    let mut mana: Vec<ManaType> = land.iter().map(|option| option.produces).collect();
    mana.sort_unstable();
    let same = kinds.iter_mut().find(|kind| {
        name.is_some() && kind.name == name && kind.looks == looks && kind.mana == mana
    });
    match same {
        Some(kind) => kind.lands.push(land),
        None => kinds.push(Kind {
            name,
            looks,
            mana,
            lands: vec![land],
        }),
    }
}

/// The search over how many lands of each kind are tapped; it stops at the second set that pays.
struct Search<'a> {
    kinds: &'a [Kind],
    cost: &'a ManaCost,
    spend: &'a Spend,
    tries: usize,
    found: usize,
}

impl Search<'_> {
    /// Takes lands of the kinds from `at` on until `needed` are taken with those in `taken`.
    fn take(&mut self, at: usize, needed: usize, taken: &mut Vec<ManaOption>) {
        if self.found > 1 || self.tries > MOST_TRIES {
            return;
        }
        if needed == 0 {
            self.tries += 1;
            if pays(self.cost, taken, 0, self.spend) {
                self.found += 1;
            }
            return;
        }
        let left: usize = self.kinds[at..].iter().map(|kind| kind.lands.len()).sum();
        let Some(kind) = self.kinds.get(at).filter(|_| left >= needed) else {
            return;
        };
        let mark = taken.len();
        for count in 0..=kind.lands.len().min(needed) {
            if count > 0 {
                taken.extend(kind.lands[count - 1].iter().cloned());
            }
            self.take(at + 1, needed - count, taken);
        }
        taken.truncate(mark);
    }
}
