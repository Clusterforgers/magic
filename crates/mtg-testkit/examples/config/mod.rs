//! Levels with changed settings, by name: `<level>*<share>[:<setting>=<value>,...]` thinks what the level's clock buys
//! at a live table (`Settings::paced`) times `share`, whatever the machine's load; `@` in place of `*` thinks on the
//! clock times `share`. The settings are those of the tree search and the policy constants (`veryhard*0.5:doubt=0.5`);
//! `with=130` plays a rule that is off, and again for each further one; `windows=all` seats it at a table that asks at every priority, `windows=bare` at one that asks it no end step.

use mtg_core::ids::PlayerId;
use mtg_engine::decision::Answer;
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::knobs::{Knobs, PACKS, names_rule, on_trial, with_knobs};
use mtg_testkit::brain::windows::Windows;
use mtg_testkit::brain::{Deep, HeuristicBot, SeatBrain, Settings};

/// A level as changed.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub settings: Settings,
    pub knobs: Knobs,
    /// Where the table asks it, when not at the windows of the program.
    pub windows: Option<Windows>,
}

/// A brain that plays with its own policy constants.
pub struct Knobbed {
    pub inner: Box<dyn SeatBrain>,
    pub knobs: Knobs,
}

impl SeatBrain for Knobbed {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let inner = &mut self.inner;
        with_knobs(self.knobs, || inner.choose(decision, table))
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// The brain of `config` for `seat`.
pub fn make(config: &Config, seed: u64, seat: PlayerId) -> Box<dyn SeatBrain> {
    Box::new(Knobbed {
        inner: Box::new(HeuristicBot::new(seed, seat, config.settings)),
        knobs: config.knobs,
    })
}

/// `number` as the rule a tool leaves out (`Knobs::without`); one that names no rule would measure nothing.
pub fn left_out(number: f64) -> f64 {
    assert!(names_rule(number), "no rule has the number {number}");
    number
}

/// The config called `name`; `None` when it is a level's plain name.
pub fn named(name: &str) -> Option<Config> {
    let (level, rest) = name.split_once(['*', '@'])?;
    let mut settings = match level {
        "normal" => Settings::NORMAL,
        "hard" => Settings::HARD,
        "veryhard" => Settings::VERY_HARD,
        other => panic!("unknown level {other}"),
    };
    let (share, changes) = rest.split_once(':').unwrap_or((rest, ""));
    let share: f64 = share.parse().unwrap();
    if name.contains('@') {
        settings.time = settings.time.map(|time| time.mul_f64(share));
    } else {
        settings = settings.paced();
    }
    let mut knobs = Knobs::TUNED;
    let mut windows = None;
    for pair in changes.split(',').filter(|s| !s.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap();
        if name == "windows" {
            windows = Windows::named(value);
            continue;
        }
        let value: f64 = value.parse().unwrap();
        match name {
            "sense" => knobs.sense = value,
            "without" => knobs.without = left_out(value),
            "with" => knobs.trial |= on_trial(left_out(value) as u32),
            "x0" => knobs.x[0] = value,
            "x1" => knobs.x[1] = value,
            "x2" => knobs.x[2] = value,
            "x3" => knobs.x[3] = value,
            "only" => knobs.only = value,
            "pack" => {
                assert!(
                    (1.0..=PACKS).contains(&value),
                    "no pack has the number {value}"
                );
                knobs.pack = value;
            }
            "aim" => knobs.aim = value,
            "combos" => knobs.combos = value,
            "winner" => knobs.winner = value,
            "winner_aim" => knobs.winner_aim = value,
            "winner_from" => knobs.winner_from = value,
            "answers" => knobs.answers = value,
            "reserve" => knobs.reserve = value,
            "margin" => knobs.margin = value,
            "tap_out" => knobs.tap_out = value,
            "reactive" => knobs.reactive = value,
            "hold_base" => knobs.hold_base = value,
            "hold_combo" => knobs.hold_combo = value,
            "instant_wait" => knobs.instant_wait = value,
            "flash_wait" => knobs.flash_wait = value,
            "archenemy" => knobs.archenemy = value,
            "wall" => knobs.wall = value,
            "rival" => knobs.rival = value,
            "spread" => knobs.spread = value,
            "keen" => knobs.keen = value,
            "rivals" => knobs.rivals = value,
            "strongest" => settings.weights.strongest = value,
            "press" => settings.weights.press = value,
            "defend" => settings.weights.defend = value,
            "sims" => settings.sims = value as u32,
            "combat" => settings.combat_search = value > 0.0,
            "lookahead" => settings.lookahead = value > 0.0,
            "sequences" => settings.sequences = value > 0.0,
            "depth" => settings.depth = value as u8,
            _ => {
                if let Some(deep) = &mut settings.deep {
                    change(deep, name, value);
                }
            }
        }
    }
    if let Some(deep) = &mut settings.deep {
        deep.work = deep
            .work
            .map(|work| (f64::from(work) * share).round() as u32);
        deep.time = deep.time.map(|time| time.mul_f64(share));
        deep.iterations = (f64::from(deep.iterations) * share).round() as u32;
    }
    Some(Config {
        settings,
        knobs,
        windows,
    })
}

/// Sets the tree search's setting `name`.
pub fn change(deep: &mut Deep, name: &str, value: f64) {
    match name {
        "iterations" => deep.iterations = value as u32,
        "trust" => deep.trust = value,
        "doubt" => deep.doubt = value,
        "guard" => deep.guard = value,
        "scale" => deep.scale = value,
        "explore" => deep.explore = value,
        "turns" => deep.turns = value as u32,
        "judged" => deep.judged = value > 0.0,
        other => panic!("unknown setting {other}"),
    }
}
