//! How a boss scales: its innate's level by depth (bosses the party defeated in the run) and Heat, its life and
//! reinforcements by party size only, and the rounds its two phases begin in (`docs/delves.md`, Difficulty).

use crate::run::{
    BOSS_SCALE_FROM, DUO_SPREAD_FROM, PARTY_SCALE_FROM, REINFORCEMENTS_FADE_FROM,
    THEME_REINFORCEMENTS_FROM, THEME_SUPPLIES_FROM, WARBANDS_GROWN_FROM,
};
use mtg_engine::spotlight::Duo;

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
/// The life either of two heroes may trail the other by from [`DUO_SPREAD_FROM`] before the boss leaves them alone.
pub const DUO_LIFE_GAP: u32 = 10;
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

    /// The heroes after [`PARTY_BASE`] in a party of `heroes` from [`PARTY_SCALE_FROM`]; none before.
    fn beyond(heroes: usize, generation: u32) -> usize {
        if generation >= PARTY_SCALE_FROM {
            heroes.clamp(1, MOST).saturating_sub(PARTY_BASE)
        } else {
            0
        }
    }

    /// How a boss spreads its pressure against `heroes` heroes in a run of content `generation`: [`DUO_CAP`] and
    /// [`DUO_LIFE_GAP`] against two heroes from [`DUO_SPREAD_FROM`], else none (the engine's default).
    pub fn duo(heroes: usize, generation: u32) -> Option<Duo> {
        (heroes == 2 && generation >= DUO_SPREAD_FROM).then_some(Duo {
            cap: DUO_CAP,
            life_gap: Some(DUO_LIFE_GAP),
            lull: None,
            whole_fight: false,
        })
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
    /// [`THEME_SUPPLIES_FROM`] the theme's [`SUPPLIES`] against two or more heroes; from
    /// [`THEME_REINFORCEMENTS_FROM`] at most `most` (`Theme::boss_reinforcements_most`) reinforcements, each further one
    /// coming as [`SUPPLIES`]; from [`PARTY_SCALE_FROM`] the [`Scale::warbands`] of the heroes after [`PARTY_BASE`] in
    /// place of their reinforcements, faded or not.
    pub fn theme_reinforcements(
        heroes: usize,
        generation: u32,
        (supplies, most): (usize, Option<usize>),
        relics: usize,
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
        if generation >= THEME_SUPPLIES_FROM && heroes >= 2 {
            all.extend(std::iter::repeat_n(SUPPLIES.to_owned(), supplies));
        }
        all.extend(std::iter::repeat_n(
            WARBAND.to_owned(),
            Self::warbands(heroes, generation),
        ));
        all
    }
}
