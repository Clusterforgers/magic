//! Whether one payment is at least as good as every other, so there is nothing to ask (`docs/engine.md`, Paying): what it
//! leaves untapped can do all that any other payment would have left. It is judged from the sources and the cost alone,
//! which everybody sees, so a payment that is asked tells nothing about a hand or a library. In doubt it is asked.

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::Effect;
use mtg_cards::spend::{SpendFilter, SpendOn};
use mtg_cards::value::CounterKind;
use mtg_core::card::Supertype;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};

use crate::abilities::AbilityRef;
use crate::ability_reader;
use crate::characteristics::{characteristics, controller_of};
use crate::decision::PayOptions;
use crate::help::Help;
use crate::mana::{ManaOption, ManaPool, Payment, auto_payment_with};
use crate::mana_snow;
use crate::mana_sole::{by_permanent, helps, is_mere_artifact, is_plain_source};
use crate::object::{GameObject, PermanentState};
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// The most sets of sources that are compared; a payment with more is asked.
const MOST_SETS: usize = 4096;

/// The types of mana one unit may be, a bit each ([`ManaType::index`]).
type Types = u8;

/// The bits of the five colors: mana of a color pays all that colorless mana pays, but for `{C}`.
const COLORS: Types = {
    let every = (1 << 6) - 1;
    every & !COLORLESS
};
const COLORLESS: Types = 1 << 5;

/// Sources a payment tells nothing apart by.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // independent facts of a source
struct Kind {
    /// The mana one of them adds without a cost to its player, a unit each.
    free: Vec<Types>,
    /// The same with what also costs life.
    whole: Vec<Types>,
    /// What it adds at most to this payment in any way it has, one that spends a counter or mana of its own too.
    most: Vec<Types>,
    /// One of its ways takes mana in, which may turn mana of one type into another.
    turns: bool,
    /// Mana of it does more than pay here (a rider, an effect beside the mana), so that it is tapped is a choice.
    gives: bool,
    /// What it could do beside adding mana, told by its name and whether it came this turn.
    use_of: Option<(Option<String>, ObjectId, bool)>,
    /// It is spent for good, not tapped (a Treasure).
    lost: bool,
    /// Snow mana pays more.
    snow: bool,
    /// It may be tapped without a question: a land or a mere artifact.
    plain: bool,
    each: Vec<Vec<ManaOption>>,
}

/// The payment to make for `payer` without a question, if one is at least as good as every other.
pub(crate) fn best_payment(
    state: &GameState,
    payer: PlayerId,
    options: &PayOptions,
) -> Option<Payment> {
    let PayOptions {
        cost, pool, spend, ..
    } = options;
    let (pips, total) = pips(cost)?;
    let counts_mana = !spend.ce7_wishes.is_empty()
        || spend.r112_x_one_each > 0
        || spend.r111_pays.is_some()
        || spend.snow_any_color;
    if counts_mana
        || total == 0
        || !pool.is_empty()
        || !options.announced.is_empty()
        || !options.help().is_empty()
        || hears_taps(state)
    {
        return None;
    }
    let own = options.ability.as_deref();
    let taps_others = taps_others(state, payer);
    let mut kinds: Vec<Kind> = Vec::new();
    for source in by_permanent(&options.sources) {
        if !helps(&source, cost, spend) {
            continue;
        }
        let kind = kind_of(state, payer, own, spend, source)?.wanted(taps_others);
        match kinds.iter_mut().find(|other| other.is(&kind)) {
            Some(same) => same.each.extend(kind.each),
            None => kinds.push(kind),
        }
    }
    // Lands are tapped before artifacts where the two are worth the same.
    for kind in &mut kinds {
        kind.each
            .sort_by_key(|source| source.iter().any(|option| option.nonland));
    }
    let colorless_counts = asks_colorless(state, payer);
    let mut search = Search {
        kinds: &kinds,
        pips: &pips,
        total,
        tries: 0,
        sets: Vec::new(),
    };
    search.take(0, 0, &mut vec![0; kinds.len()]);
    if search.tries > MOST_SETS {
        return None;
    }
    let compare = Compare {
        kinds: &kinds,
        pips: &pips,
        total,
        colorless_counts,
    };
    let sets = search.sets;
    let mut best: Option<&Vec<usize>> = None;
    for set in sets.iter().filter(|set| compare.is_free(set)) {
        if best.is_none_or(|held| !compare.covers(held, set) && compare.covers(set, held)) {
            best = Some(set);
        }
    }
    let best = best.filter(|best| sets.iter().all(|other| compare.covers(best, other)))?;
    let taken: Vec<ManaOption> = kinds
        .iter()
        .zip(best)
        .flat_map(|(kind, &count)| kind.each[..count].iter().flatten())
        .filter(|option| is_clean(option))
        .cloned()
        .collect();
    let payment = auto_payment_with(cost, &ManaPool::default(), &taken, Help::NONE, 0, spend)?;
    (payment.life == 0 && payment.taps.len() == best.iter().sum::<usize>()).then_some(payment)
}

/// Which of `costs` `player` could pay now, one at a time, with mana alone from what they control: how a measure tells what
/// a payment left them.
pub fn could_pay(state: &GameState, player: PlayerId, costs: &[ManaCost]) -> Vec<bool> {
    let sources = crate::priority::mana_options(state, player);
    let pool = ManaPool::default();
    let spend = crate::spend::Spend::other();
    costs
        .iter()
        .map(|cost| auto_payment_with(cost, &pool, &sources, Help::NONE, 0, &spend).is_some())
        .collect()
}

/// What each colored part of `cost` takes and how much mana it takes in all; `None` for a symbol that can be paid another way
/// than with one mana.
fn pips(cost: &ManaCost) -> Option<(Vec<Types>, usize)> {
    let mut pips = Vec::new();
    for symbol in cost.symbols() {
        match symbol {
            ManaSymbol::Generic(_) => {}
            ManaSymbol::Colored(color) => pips.push(bit(ManaType::from(*color))),
            ManaSymbol::Colorless => pips.push(COLORLESS),
            ManaSymbol::Hybrid(one, other) => {
                pips.push(bit(ManaType::from(*one)) | bit(ManaType::from(*other)));
            }
            _ => return None,
        }
    }
    Some((pips, usize::try_from(cost.mana_value()).ok()?))
}

const fn bit(mana: ManaType) -> Types {
    1 << mana.index()
}

/// Whether using `option` does no more than tap or sacrifice its source, pay life and add mana that pays for anything.
fn is_clean(option: &ManaOption) -> bool {
    (!option.extra || option.only_hurts)
        && !option.is_costly()
        && (option.only.is_empty() || mana_snow::is_snow(&option.only))
}

/// Whether mana of `option` spent here sets something off or changes the spell it pays for.
fn has_rider(option: &ManaOption, spend: &Spend) -> bool {
    let holds = |filter: &SpendFilter| filter.holds(&spend.traits);
    option.only.iter().any(|on| match on {
        SpendOn::When(rider) => rider.abilities || holds(&rider.spell),
        SpendOn::Uncounterable(filter) => holds(filter),
        SpendOn::Enters(bonus) => holds(&bonus.spell),
        _ => false,
    })
}

/// Whether the mana abilities of `id` do nothing but add mana, whatever they cost: what a use of one beside its mana comes
/// to is then a price (a charge counter, an exertion), never a gain.
fn only_adds(state: &GameState, id: ObjectId) -> bool {
    let priced = |item: &CostItem| match item {
        CostItem::Mana(_)
        | CostItem::Tap
        | CostItem::SacrificeSelf
        | CostItem::PayLife(_)
        | CostItem::Exert => true,
        CostItem::RemoveCounters {
            counter: Some(counter),
            from: None,
            ..
        } => !matches!(
            counter,
            CounterKind::PlusOnePlusOne | CounterKind::MinusOneMinusOne
        ),
        _ => false,
    };
    ability_reader::abilities_of(state, id)
        .iter()
        .filter(|(_, rules)| rules.is_mana_ability())
        .all(|(_, rules)| {
            matches!(&**rules, Ability::Activated { cost, effects, .. }
                if cost.0.iter().all(priced)
                    && matches!(effects.as_slice(), [Effect::AddMana { .. }]))
        })
}

/// Whether paying for `ability` takes its source away or taps it, so that nothing it could do later is kept with it.
fn takes_its_source(state: &GameState, ability: AbilityRef) -> bool {
    ability_reader::ability(state, ability).is_none_or(|rules| match &*rules {
        Ability::Activated { cost, .. } => cost
            .0
            .iter()
            .any(|item| !matches!(item, CostItem::Mana(_) | CostItem::PayLife(_))),
        _ => true,
    })
}

/// The kind of `source`; `None` for one whose use is more than its mana, or cannot be told ahead.
fn kind_of(
    state: &GameState,
    payer: PlayerId,
    own: Option<&AbilityRef>,
    spend: &Spend,
    source: Vec<ManaOption>,
) -> Option<Kind> {
    let first = source.first()?;
    let id = first.source.object;
    let readable = |option: &ManaOption| {
        !(option.exile || (option.tapless && !option.sacrifice) || option.repeat)
            && option.energy == 0
            && option.takes.is_empty()
            && option.r120_restricted.is_empty()
    };
    let own = own.filter(|ability| ability.object == id);
    if own.is_some_and(|ability| takes_its_source(state, *ability))
        || !source.iter().all(readable)
        || controller_of(state, id) != Some(payer)
    {
        return None;
    }
    let units = |hurts: bool| {
        let mut made = source
            .iter()
            .filter(|option| is_clean(option))
            .filter(|option| hurts || !(option.only_hurts || option.life > 0))
            .map(ManaOption::made);
        let Some(first) = made.next() else {
            return Some(Vec::new());
        };
        let rest: Vec<_> = made.collect();
        if first.len() == 1 && rest.iter().all(|one| one.len() == 1) {
            let all = rest.iter().flatten().chain(&first);
            return Some(vec![all.fold(0, |types, mana| types | bit(*mana))]);
        }
        // Several mana with a choice among them: which goes with which is not told apart here.
        rest.iter()
            .all(|one| *one == first)
            .then(|| first.iter().map(|mana| bit(*mana)).collect())
    };
    let (free, whole) = (units(false)?, units(true)?);
    if !free.is_empty() && free.len() != whole.len() {
        return None;
    }
    let strange: Vec<&ManaOption> = source.iter().filter(|option| !is_clean(option)).collect();
    let paying = || strange.iter().filter(|option| spend.allows(&option.only));
    let mut most = whole.clone();
    let types = paying()
        .flat_map(|option| option.made())
        .fold(0, |all, mana| all | bit(mana));
    let adds = |option: &&&ManaOption| {
        let price = usize::try_from(option.cost.mana_value()).unwrap_or(usize::MAX);
        option.made().len().saturating_sub(price)
    };
    most.resize(
        paying()
            .map(|option| adds(&option))
            .max()
            .unwrap_or(0)
            .max(most.len()),
        0,
    );
    for unit in &mut most {
        *unit |= types;
    }
    let turns = paying().any(|option| option.is_costly());
    let gives = paying().any(|option| has_rider(option, spend))
        || (paying().any(|option| option.extra && !option.only_hurts) && !only_adds(state, id));
    let permanent = state.object(id).and_then(GameObject::permanent)?;
    let bare = permanent.counters().next().is_none() && state.attachments_of(id).is_empty();
    let creature = characteristics(state, id).is_some_and(|looks| looks.is_creature());
    let lost = source.iter().any(ManaOption::gives_up);
    let used = creature
        || !bare
        || !strange.is_empty()
        || own.is_some()
        || source.iter().any(|option| option.other_use)
        || (first.nonland && !lost && !is_mere_artifact(state, id));
    let alone = if bare { ObjectId(0) } else { id };
    let use_of = used.then(|| {
        (
            state.name_of(id),
            alone,
            PermanentState::summoning_sick(permanent),
        )
    });
    let clean: Vec<ManaOption> = source.iter().filter(|o| is_clean(o)).cloned().collect();
    let plain = !lost && !gives && own.is_none() && !free.is_empty();
    Some(Kind {
        plain: plain && is_plain_source(state, &clean),
        free,
        whole,
        most,
        turns,
        gives,
        use_of,
        lost,
        snow: source.iter().any(|option| mana_snow::is_snow(&option.only)),
        each: vec![source],
    })
}

/// Whether a permanent's trigger may hear a tap, so it is no matter of mana alone what is tapped.
fn hears_taps(state: &GameState) -> bool {
    state.zone(Zone::Battlefield).iter().any(|id| {
        ability_reader::abilities_of(state, *id)
            .iter()
            .any(|(_, rules)| {
                let Ability::Triggered { when, .. } = &**rules else {
                    return false;
                };
                // In doubt it hears.
                serde_json::to_string(when).map_or(true, |text| text.contains("Tapped"))
            })
    })
}

/// Whether `payer` controls an ability that taps other permanents, for which any of them may be wanted untapped.
fn taps_others(state: &GameState, payer: PlayerId) -> bool {
    state.zone(Zone::Battlefield).iter().any(|id| {
        controller_of(state, *id) == Some(payer)
            && ability_reader::abilities_of(state, *id)
                .iter()
                .any(|(_, rules)| {
                    matches!(&**rules, Ability::Activated { cost, .. }
                        if cost.0.iter().any(|item| matches!(item, CostItem::TapPermanents { .. })))
                })
    })
}

/// Whether something everybody sees of `payer` costs `{C}`, which colored mana does not pay, or lets on that a card of
/// theirs does: a basic land of no color, which a deck plays for nothing else beside its colors.
fn asks_colorless(state: &GameState, payer: PlayerId) -> bool {
    let wastes = |id: &ObjectId| {
        controller_of(state, *id) == Some(payer)
            && state.object(*id).is_some_and(|object| {
                let card = object.card();
                card.supertypes.contains(&Supertype::Basic) && card.subtypes.is_empty()
            })
    };
    if state.zone(Zone::Battlefield).iter().any(wastes) {
        return true;
    }
    [
        Zone::Battlefield,
        Zone::Graveyard(payer),
        Zone::Command(payer),
        Zone::Exile,
    ]
    .into_iter()
    .flat_map(|zone| state.zone(zone))
    .filter(|id| {
        state
            .object(**id)
            .is_some_and(|object| object.owner() == payer || object.controller() == payer)
    })
    .any(|id| {
        let costs = |cost: &ManaCost| cost.symbols().contains(&ManaSymbol::Colorless);
        state.object(*id).is_some_and(|object| {
            object.permanent().is_none()
                && object
                    .card()
                    .faces
                    .iter()
                    .any(|face| face.mana_cost.as_ref().is_some_and(costs))
        }) || ability_reader::abilities_of(state, *id)
            .iter()
            .any(|(_, rules)| match &**rules {
                Ability::Activated { cost, .. } => serde_json::to_string(cost)
                    .map_or(true, |text| {
                        text.contains("{C}") || text.contains("Colorless")
                    }),
                _ => false,
            })
    })
}

impl Kind {
    /// The kind, with a use of its own when another ability of its controller may tap it (`others`).
    fn wanted(mut self, others: bool) -> Kind {
        if others && self.use_of.is_none() {
            self.use_of = Some((None, ObjectId(0), false));
        }
        self
    }

    /// Whether a payment that takes one or the other is the same.
    fn is(&self, other: &Kind) -> bool {
        self.free == other.free
            && self.whole == other.whole
            && self.most == other.most
            && self.turns == other.turns
            && self.gives == other.gives
            && self.use_of == other.use_of
            && self.lost == other.lost
            && self.snow == other.snow
            && self.plain == other.plain
    }

    fn adds(&self) -> usize {
        self.most.len()
    }
}

/// Whether each of `needs` finds a unit of its own in `units` that `fits` it.
fn matches(needs: &[Types], units: &[Types], fits: impl Fn(Types, Types) -> bool) -> bool {
    fn seek(
        need: usize,
        fits: &impl Fn(usize, usize) -> bool,
        held: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        for unit in 0..held.len() {
            if seen[unit] || !fits(need, unit) {
                continue;
            }
            seen[unit] = true;
            if held[unit].is_none_or(|other| seek(other, fits, held, seen)) {
                held[unit] = Some(need);
                return true;
            }
        }
        false
    }
    let fits = |need: usize, unit: usize| fits(needs[need], units[unit]);
    let mut held = vec![None; units.len()];
    needs.len() <= units.len()
        && (0..needs.len()).all(|need| seek(need, &fits, &mut held, &mut vec![false; units.len()]))
}

/// The sets of sources, as many of each kind, that pay with none to spare.
struct Search<'a> {
    kinds: &'a [Kind],
    pips: &'a [Types],
    total: usize,
    tries: usize,
    sets: Vec<Vec<usize>>,
}

impl Search<'_> {
    fn take(&mut self, at: usize, made: usize, taken: &mut Vec<usize>) {
        if self.tries > MOST_SETS {
            return;
        }
        if made >= self.total {
            self.tries += 1;
            if pays(self.kinds, self.pips, self.total, taken, |kind| &kind.most) {
                let spare = (0..taken.len()).filter(|&at| taken[at] > 0).any(|at| {
                    let mut fewer = taken.clone();
                    fewer[at] -= 1;
                    pays(self.kinds, self.pips, self.total, &fewer, |kind| &kind.most)
                });
                if !spare {
                    self.sets.push(taken.clone());
                }
                return;
            }
        }
        let left = |from: usize| -> usize {
            let of = |kind: &Kind| kind.each.len() * kind.adds();
            self.kinds[from..].iter().map(of).sum()
        };
        if made + left(at) < self.total || taken.iter().sum::<usize>() >= self.total {
            return;
        }
        for next in at..self.kinds.len() {
            let kind = &self.kinds[next];
            let room = self.total - taken.iter().sum::<usize>();
            for count in 1..=kind.each.len().min(room) {
                taken[next] = count;
                self.take(next + 1, made + count * kind.adds(), taken);
            }
            taken[next] = 0;
        }
    }
}

/// Whether `taken` of each kind pay the cost with the mana `of` tells.
fn pays(
    kinds: &[Kind],
    pips: &[Types],
    total: usize,
    taken: &[usize],
    of: impl Fn(&Kind) -> &Vec<Types>,
) -> bool {
    let units: Vec<Types> = kinds
        .iter()
        .zip(taken)
        .flat_map(|(kind, &count)| {
            of(kind)
                .iter()
                .copied()
                .cycle()
                .take(of(kind).len() * count)
        })
        .collect();
    // Mana turned into another type is not followed: it may be any.
    let turns = kinds
        .iter()
        .zip(taken)
        .any(|(kind, count)| kind.turns && *count > 0);
    units.len() >= total && (turns || matches(pips, &units, |pip, unit| pip & unit != 0))
}

/// Whether `taken` of each kind pay the cost with what they add without a cost to their player.
fn pays_exactly(kinds: &[Kind], pips: &[Types], total: usize, taken: &[usize]) -> bool {
    let units: Vec<Types> = kinds
        .iter()
        .zip(taken)
        .flat_map(|(kind, &count)| std::iter::repeat_n(&kind.free, count).flatten().copied())
        .collect();
    units.len() >= total && matches(pips, &units, |pip, unit| pip & unit != 0)
}

/// What two payments leave their player, held against each other.
struct Compare<'a> {
    kinds: &'a [Kind],
    pips: &'a [Types],
    total: usize,
    /// Colorless mana is worth more than some of a color to this player.
    colorless_counts: bool,
}

impl Compare<'_> {
    /// Whether `set` may be tapped without a question: plain sources, and no life for their mana.
    fn is_free(&self, set: &[usize]) -> bool {
        self.kinds
            .iter()
            .zip(set)
            .all(|(kind, count)| *count == 0 || kind.plain)
            && pays_exactly(self.kinds, self.pips, self.total, set)
    }

    /// Whether what `one` leaves untapped does all that `other` leaves: each source that `other` keeps and `one`
    /// taps has a source of its own that `one` keeps and `other` taps, and so has each mana that `other` leaves floating.
    fn covers(&self, one: &[usize], other: &[usize]) -> bool {
        // The sources `other` keeps, a need each, or a need for each mana of one that makes several.
        let mut needs: Vec<(usize, Types)> = Vec::new();
        let mut kept: Vec<usize> = Vec::new();
        for (at, kind) in self.kinds.iter().enumerate() {
            for _ in other[at]..one[at] {
                if kind.use_of.is_some() || kind.lost || kind.snow {
                    return false;
                }
                needs.extend(kind.whole.iter().map(|unit| (at, *unit)));
            }
            // What the mana does beside paying would be given up unasked.
            if kind.gives && other[at] > one[at] {
                return false;
            }
            kept.extend((one[at]..other[at]).map(|_| at));
        }
        let floats: usize = self
            .kinds
            .iter()
            .zip(other)
            .map(|(kind, count)| kind.adds() * count)
            .sum::<usize>()
            - self.total;
        if floats > 0 {
            // Which mana floats is the payer's choice, so any that the set makes counts.
            let made = self
                .kinds
                .iter()
                .zip(other)
                .filter(|(_, count)| **count > 0);
            let types = made
                .flat_map(|(kind, _)| &kind.most)
                .fold(0, |all, unit| all | unit);
            needs.extend((0..floats).map(|_| (usize::MAX, types)));
        }
        let fits = |need: usize, unit: usize| self.keeps(needs[need], &self.kinds[kept[unit]]);
        // Numbers stand for the needs and the sources, so that both are told apart by more than their mana.
        let number = |len: usize| {
            (0..len)
                .filter_map(|n| u8::try_from(n).ok())
                .collect::<Vec<u8>>()
        };
        let (wanted, held) = (number(needs.len()), number(kept.len()));
        wanted.len() == needs.len()
            && held.len() == kept.len()
            && matches(&wanted, &held, |need, unit| fits(need.into(), unit.into()))
    }

    /// Whether a source of `kind`, kept untapped, does what one mana of the kind numbered in `need` would.
    fn keeps(&self, (at, types): (usize, Types), kind: &Kind) -> bool {
        let free = |unit: Types| {
            let short = types & !unit;
            short == 0 || (short == COLORLESS && !self.colorless_counts && unit & COLORS != 0)
        };
        // Mana that costs life at the source given up may cost life at the one kept.
        let unhurt = self.kinds.get(at).map_or(types, |need| {
            let of = need.free.iter().fold(0, |all, unit| all | unit);
            types & of
        });
        let covers_free = kind.free.iter().any(|unit| {
            let short = unhurt & !unit;
            short == 0 || (short == COLORLESS && !self.colorless_counts && unit & COLORS != 0)
        });
        covers_free && kind.whole.iter().any(|unit| free(*unit))
    }
}
