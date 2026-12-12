//! How a boss scales: its innate's level by depth (bosses the party defeated in the run) and Heat, its life and
//! reinforcements by party size only, and the rounds its two phases begin in (`docs/delves.md`, Difficulty).

use crate::run::{
    BOSS_SCALE_FROM, DUO_SPREAD_FROM, DUO_SUPPLIES_FROM, PARTY_SCALE_FROM,
    REINFORCEMENTS_FADE_FROM, THEME_REINFORCEMENTS_FROM, THEME_SUPPLIES_FROM, WARBANDS_GROWN_FROM,
};

/// The most heroes in a party.
pub const MOST: usize = 6;
/// The hottest Heat.
pub const MAX_HEAT: u8 = 3;
/// The rounds whose last turn's end step begins Phase 1 and Phase 2.
pub const PHASE_ROUNDS: [u32; 2] = [8, 14];
/// A boss's life against one hero.
pub const BOSS_LIFE: i32 = 40;
/// What each hero after the first adds to a boss's life.
pub const BOSS_LIFE_PER_HERO: i32 = 15;
/// The card a boss brings once for each hero after the first, from [`BOSS_SCALE_FROM`].
pub const REINFORCEMENT: &str = "reinforcements";
/// The half reinforcement (an additional card each draw step) a theme may add from [`THEME_SUPPLIES_FROM`].
pub const SUPPLIES: &str = "supplies";
/// The card a boss brings for each hero after [`PARTY_BASE`], from [`PARTY_SCALE_FROM`].
pub const WARBAND: &str = "warband";
/// The most heroes that each bring the boss a reinforcement from [`PARTY_SCALE_FROM`]; the further ones bring
/// [`WARBANDS`] instead.
pub const PARTY_BASE: usize = 3;
/// The [`WARBAND`]s a boss brings by the heroes after [`PARTY_BASE`] (none to three), from [`PARTY_SCALE_FROM`]: a
/// sixth hero brings two.
pub const WARBANDS: [usize; MOST - PARTY_BASE + 1] = [0, 1, 2, 4];
/// The [`WARBAND`]s a boss brings by the heroes after [`PARTY_BASE`] from [`WARBANDS_GROWN_FROM`]: one more than
/// [`WARBANDS`] for the fourth and fifth hero, two more for the sixth.
pub const WARBANDS_GROWN: [usize; MOST - PARTY_BASE + 1] = [0, 2, 3, 6];
/// The relic count from which a boss brings no reinforcement, from [`REINFORCEMENTS_FADE_FROM`].
pub const FADE_RELICS: usize = 6;
/// The share of the window's pressure, in percent, either of two heroes may take from [`DUO_SPREAD_FROM`] before the
/// boss leaves them alone (the engine's default is 60).
pub const DUO_CAP: u32 = 50;
/// The starting life of an eased boss ([`Scale::eased`]), in place of [`Scale::boss_life`]'s 55 against two heroes.
pub const DUO_BOSS_LIFE: i32 = 75;
/// The bosses of a run whose depth counts one point each; beyond them every second boss adds a point.
pub const FULL_DEPTH: u32 = 4;

/// The boss's scaling rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale;

impl Scale {
    /// The level (1 to [`LEVELS`](crate::innate::LEVELS)) of a boss's innate at `depth` (bosses the party defeated in
    /// the run, over all floors) and `heat`: `1 + (depth points + Heat) / 2`.
    pub fn innate_level(depth: u32, heat: u8) -> u8 {
        let points = if depth < FULL_DEPTH {
            depth
        } else {
            FULL_DEPTH + (depth - FULL_DEPTH) / 2
        };
        let level = 1 + u32::midpoint(points, u32::from(heat.min(MAX_HEAT)));
        u8::try_from(level.min(u32::from(crate::innate::LEVELS))).unwrap_or(crate::innate::LEVELS)
    }

    /// A boss's starting life against `heroes` heroes (at least one).
    pub fn boss_life(heroes: usize) -> i32 {
        let extra = i32::try_from(heroes.clamp(1, MOST) - 1).unwrap_or(0);
        BOSS_LIFE + BOSS_LIFE_PER_HERO * extra
    }

    /// Whether a boss of a theme that `eases` its bosses against two heroes (`Theme::boss_eased_for_two`) is eased
    /// against `heroes` heroes in a run of content `generation`: two heroes from [`DUO_SPREAD_FROM`].
    pub fn eased(heroes: usize, generation: u32, eases: bool) -> bool {
        eases && heroes == 2 && generation >= DUO_SPREAD_FROM
    }

    /// A boss's starting life against `heroes` heroes: [`DUO_BOSS_LIFE`] when [`Scale::eased`], else
    /// [`Scale::boss_life`].
    pub fn boss_life_in(heroes: usize, eased: bool) -> i32 {
        if eased {
            DUO_BOSS_LIFE
        } else {
            Self::boss_life(heroes)
        }
    }

    /// The heroes after [`PARTY_BASE`] in a party of `heroes` from [`PARTY_SCALE_FROM`]; none before.
    fn beyond(heroes: usize, generation: u32) -> usize {
        if generation >= PARTY_SCALE_FROM {
            heroes.clamp(1, MOST).saturating_sub(PARTY_BASE)
        } else {
            0
        }
    }

    /// The share cap a boss sets against `heroes` heroes in a run of content `generation`: [`DUO_CAP`] against two
    /// heroes from [`DUO_SPREAD_FROM`], else none (the engine's default).
    pub fn duo_cap(heroes: usize, generation: u32) -> Option<u32> {
        (heroes == 2 && generation >= DUO_SPREAD_FROM).then_some(DUO_CAP)
    }

    /// The [`WARBAND`]s a boss brings against `heroes` heroes in a run of content `generation`: [`WARBANDS`] from
    /// [`PARTY_SCALE_FROM`], [`WARBANDS_GROWN`] from [`WARBANDS_GROWN_FROM`], none before.
    pub fn warbands(heroes: usize, generation: u32) -> usize {
        let beyond = Self::beyond(heroes, generation);
        if generation >= WARBANDS_GROWN_FROM {
            WARBANDS_GROWN[beyond]
        } else {
            WARBANDS[beyond]
        }
    }

    /// The reinforcements a boss brings against `heroes` heroes in a run of content `generation`: one
    /// [`REINFORCEMENT`] for each hero after the first, none before [`BOSS_SCALE_FROM`], and from
    /// [`PARTY_SCALE_FROM`] none for the heroes after [`PARTY_BASE`].
    pub fn reinforcements(heroes: usize, generation: u32) -> Vec<String> {
        let extra = if generation >= BOSS_SCALE_FROM {
            heroes.clamp(1, MOST) - 1 - Self::beyond(heroes, generation)
        } else {
            0
        };
        vec![REINFORCEMENT.to_owned(); extra]
    }

    /// The reinforcements a boss of a theme that adds `supplies` (`Theme::boss_supplies`) and brings `relics` relics
    /// brings against `heroes` heroes in a run of content `generation`: [`Scale::reinforcements`], but
    /// none from [`REINFORCEMENTS_FADE_FROM`] with [`FADE_RELICS`] relics or more, and from
    /// [`THEME_SUPPLIES_FROM`] the theme's [`SUPPLIES`] against two or more heroes (as many [`WARBAND`]s
    /// against three or more from [`DUO_SUPPLIES_FROM`]); from
    /// [`THEME_REINFORCEMENTS_FROM`] at most `most` (`Theme::boss_reinforcements_most`) reinforcements, each further one
    /// coming as [`SUPPLIES`]; from [`PARTY_SCALE_FROM`] the [`Scale::warbands`] of the heroes after [`PARTY_BASE`] in
    /// place of their reinforcements, faded or not; [`SUPPLIES`] in place of each [`REINFORCEMENT`] when
    /// `eased` ([`Scale::eased`]).
    pub fn theme_reinforcements(
        heroes: usize,
        generation: u32,
        (supplies, most): (usize, Option<usize>),
        (relics, eased): (usize, bool),
    ) -> Vec<String> {
        let mut all = Self::reinforcements(heroes, generation);
        if generation >= REINFORCEMENTS_FADE_FROM && relics >= FADE_RELICS {
            all.clear();
        }
        if let Some(most) = most.filter(|_| generation >= THEME_REINFORCEMENTS_FROM) {
            for beyond in all.iter_mut().skip(most) {
                SUPPLIES.clone_into(beyond);
            }
        }
        if eased {
            for card in all.iter_mut().filter(|card| *card == REINFORCEMENT) {
                SUPPLIES.clone_into(card);
            }
        }
        // From three heroes a stronger board pays more than further draws (`docs/delves.md`, Tuning).
        let (least, card) = if generation >= DUO_SUPPLIES_FROM {
            (3, WARBAND)
        } else {
            (2, SUPPLIES)
        };
        if generation >= THEME_SUPPLIES_FROM && heroes >= least {
            all.extend(std::iter::repeat_n(card.to_owned(), supplies));
        }
        all.extend(std::iter::repeat_n(
            WARBAND.to_owned(),
            Self::warbands(heroes, generation),
        ));
        all
    }
}
