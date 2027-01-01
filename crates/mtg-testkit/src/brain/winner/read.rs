//! What the model of who wins reads of each side: numbers of about one from the permanents, counts and life everyone
//! sees, the nearness to a combo ([`super::super::combo::near`]), the attacks to come and, of the seat itself, its hand.
//! Nothing here depends on which unseen cards lie in a hand, on the order of a library or on a face-down card.

use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::zones::Zone;

use super::super::combo::{self, decks};
use super::super::eval::{Field, creature_value, permanent_value};
use super::super::later;
use super::super::seen::{Body, Seen};
use super::super::sim::after_combat;
use super::super::threat::{engine_beside, held_interaction, traits};

/// The names of the numbers read of a side, in their order.
pub const NAMES: [&str; 64] = [
    "life",
    "life_root",
    "life_low",
    "life_over",
    "poison",
    "commander_damage",
    "hand",
    "hand_empty",
    "library_low",
    "graveyard",
    "lands",
    "sources",
    "sources_early",
    "sources_open",
    "rocks",
    "creatures",
    "power",
    "power_root",
    "evasive",
    "toughness",
    "biggest",
    "untapped_blockers",
    "creature_worth",
    "other_worth",
    "engines",
    "board_root",
    "loyalty",
    "commander_out",
    "later",
    "to_move",
    "moved",
    "turns_away",
    "hits_hardest",
    "hits_all",
    "kills",
    "hit_hardest",
    "hit_by_all",
    "killed",
    "near_chance",
    "near_peril",
    "near_ready",
    "near_lacks_card",
    "near_lacks_mana",
    "near_laid",
    "near_copies",
    "near_tutors",
    "near_unanswered",
    "list_known",
    "list_tutors",
    "list_pieces",
    "list_answers",
    "guard",
    "guard_open",
    "own",
    "own_lands",
    "own_spells",
    "own_castable",
    "own_cost",
    "own_held",
    "own_answers",
    "own_no_land",
    "own_best",
    "share_board",
    "share_power",
];

/// The numbers read of a side.
pub const READS: usize = NAMES.len();

/// The place of `name` among [`NAMES`]; past the end when there is none.
const fn at(name: &str) -> usize {
    let mut place = 0;
    while place < READS {
        let (one, other) = (NAMES[place].as_bytes(), name.as_bytes());
        if one.len() == other.len() {
            let mut byte = 0;
            while byte < one.len() && one[byte] == other[byte] {
                byte += 1;
            }
            if byte == one.len() {
                return place;
            }
        }
        place += 1;
    }
    panic!("no such number")
}

/// One side as the seat reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// The player.
    pub player: PlayerId,
    /// Their numbers, in the order of [`NAMES`].
    pub reads: [f32; READS],
}

/// A table as the seat reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// The players still in the game, in the order of their seats.
    pub sides: Vec<Side>,
    /// The round of the game, from 1.
    pub round: u32,
    /// Whether the players have commanders.
    pub commanders: bool,
}

/// A small count as a float.
fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// `value` as a small float.
#[allow(clippy::cast_possible_truncation)]
fn small(value: f64) -> f32 {
    value.clamp(-1e4, 1e4) as f32
}

/// A total of life or power as a float.
fn whole(value: i32) -> f32 {
    small(f64::from(value))
}

/// Writes the number called by the first word at its place.
macro_rules! note {
    ($reads:expr, $($name:ident = $value:expr;)*) => {
        $( {
            const AT: usize = at(stringify!($name));
            $reads[AT] = $value;
        } )*
    };
}

/// The table as `seen`'s seat reads it, with its permanents `bodies`.
pub fn read(seen: &Seen<'_>, bodies: &[Body]) -> Table {
    let state = seen.state();
    let players = seen.alive();
    let seats = u32::try_from(state.players().len().max(1)).unwrap_or(1);
    let mut sides: Vec<Side> = players
        .iter()
        .map(|player| Side {
            player: *player,
            reads: side(seen, *player, bodies),
        })
        .collect();
    turns(seen, &mut sides);
    attacks(seen, bodies, &mut sides);
    answered(&mut sides);
    shares(&mut sides);
    Table {
        sides,
        round: seen.turn().number().saturating_sub(1) / seats + 1,
        commanders: state.commanders().next().is_some(),
    }
}

/// What `player` has by itself.
fn side(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> [f32; READS] {
    let mut reads = [0.0; READS];
    let state = seen.state();
    let life = whole(seen.life(player).clamp(0, 200));
    let hand = seen.hand_size(player);
    let library = seen.library_size(player);
    let commanders = state.commanders();
    let hit = commanders
        .map(|id| seen.commander_damage(id, player))
        .max()
        .unwrap_or(0);
    note! { reads,
        life = life.min(80.0) / 20.0;
        life_root = life.sqrt() / 4.5;
        life_low = (10.0 - life).max(0.0) / 10.0;
        life_over = (life - 40.0).clamp(0.0, 60.0) / 20.0;
        poison = small(f64::from(seen.poison(player).min(10))) / 10.0;
        commander_damage = small(f64::from(hit.min(21))) / 21.0;
        hand = count(hand.min(10)) / 5.0;
        hand_empty = f32::from(u8::from(hand == 0));
        library_low = (15.0 - count(library)).max(0.0) / 15.0;
        graveyard = count(state.zone(Zone::Graveyard(player)).len().min(60)) / 20.0;
        later = small(later::worth(seen, player).clamp(-60.0, 60.0)) / 20.0;
    }
    permanents(seen, player, bodies, &mut reads);
    combos(seen, player, bodies, &mut reads);
    if player == seen.seat() {
        own_hand(seen, bodies, &mut reads);
    }
    reads
}

/// The permanents of `player`.
fn permanents(seen: &Seen<'_>, player: PlayerId, bodies: &[Body], reads: &mut [f32; READS]) {
    let (mut lands, mut sources, mut open) = (0, 0, 0);
    let (mut creatures, mut blockers, mut biggest) = (0, 0, 0);
    let (mut power, mut evasive, mut toughness) = (0, 0, 0);
    let (mut bodies_worth, mut others_worth, mut engines) = (0.0, 0.0, 0.0);
    let (mut loyalty, mut leads) = (0, false);
    for body in bodies.iter().filter(|body| body.controller == player) {
        lands += usize::from(body.is_land());
        sources += usize::from(body.source);
        open += usize::from(body.source && !body.tapped);
        leads |= seen.is_commander(body.id);
        if body.is_creature() {
            creatures += 1;
            blockers += usize::from(!body.tapped && !body.cant_block);
            let strength = body.strength();
            toughness += body.toughness();
            bodies_worth += creature_value(body);
            if !body.keys.defender && !body.cant_attack {
                power += strength;
                biggest = biggest.max(strength);
                if body.keys.flying || body.keys.menace || body.keys.trample {
                    evasive += strength;
                }
            }
        } else if !body.is_land() {
            others_worth += permanent_value(body);
        }
        if body.chars.types.contains(CardType::Planeswalker) {
            loyalty += body.loyalty;
        }
        if !body.is_land() {
            engines += engine_beside(seen, body, bodies, true);
        }
    }
    let board = bodies_worth + others_worth + engines;
    note! { reads,
        lands = count(lands.min(20)) / 8.0;
        sources = count(sources.min(25)) / 8.0;
        sources_early = count(sources.min(6)) / 6.0;
        sources_open = count(open.min(15)) / 8.0;
        rocks = count(sources.saturating_sub(lands).min(10)) / 4.0;
        creatures = count(creatures.min(40)) / 6.0;
        power = whole(power.min(100)) / 15.0;
        power_root = whole(power).sqrt() / 4.0;
        evasive = whole(evasive.min(80)) / 12.0;
        toughness = whole(toughness.min(100)) / 15.0;
        biggest = whole(biggest.min(20)) / 6.0;
        untapped_blockers = count(blockers.min(30)) / 6.0;
        creature_worth = small(bodies_worth.min(400.0)) / 40.0;
        other_worth = small(others_worth.min(200.0)) / 20.0;
        engines = small(engines.min(150.0)) / 20.0;
        board_root = small(board.max(0.0)).sqrt() / 7.0;
        loyalty = small(f64::from(loyalty.min(30))) / 6.0;
        commander_out = f32::from(u8::from(leads));
    }
}

/// How near `player` is to a combo, what the lists the seat knows still hold, and the answers they may have ready.
fn combos(seen: &Seen<'_>, player: PlayerId, bodies: &[Body], reads: &mut [f32; READS]) {
    let near = combo::near(seen, player, bodies);
    let own = |body: &&Body| body.controller == player && body.source;
    let sources = bodies.iter().filter(own).count();
    let open = bodies.iter().filter(own).filter(|b| !b.tapped).count();
    let list = decks::unseen(seen, player);
    let best = |wanted: &dyn Fn(&combo::Line) -> bool| {
        let lines = near.lines.iter().filter(|line| wanted(line));
        small(lines.map(|line| line.chance).fold(0.0, f64::max))
    };
    let paid = |line: &combo::Line| usize::try_from(line.mana).unwrap_or(usize::MAX) <= sources;
    let copies = near.lines.first().and_then(|line| line.missing);
    let copies = copies.map_or(0, |card| list.as_ref().map_or(0, |list| list.copies(card)));
    let chance = small(near.chance());
    note! { reads,
        near_chance = chance;
        near_peril = chance * chance;
        near_ready = best(&|line| line.missing.is_none() && paid(line));
        near_lacks_card = best(&|line| line.missing.is_some());
        near_lacks_mana = best(&|line| !paid(line));
        near_laid = best(&|line| line.laid);
        near_copies = small(f64::from(copies.min(4))) / 2.0;
    }
    let hidden = seen.hand_size(player);
    let state = seen.state();
    let mut guard = if player == seen.seat() || hidden == 0 {
        0.0
    } else {
        // Without the list as many as decks hold on average.
        0.08
    };
    if let Some(list) = &list {
        let pieces: u32 = list.pieces.iter().map(|(_, copies)| copies).sum();
        let tutors = small(f64::from(list.tutors.min(20)));
        note! { reads,
            near_tutors = chance * tutors / 5.0;
            list_known = 1.0;
            list_tutors = tutors / 5.0;
            list_pieces = small(f64::from(pieces.min(60))) / 20.0;
            list_answers = small(f64::from(list.answers.min(40))) / 10.0;
        }
        guard = small(f64::from(list.answers)) / count((hidden + seen.library_size(player)).max(1));
    }
    let guard = if player == seen.seat() {
        let holds = seen.own_hand().iter().any(|id| {
            let mana = usize::try_from(seen.mana_value(*id)).unwrap_or(usize::MAX);
            let answers = |card| decks::read(card).answer;
            seen.card(*id).is_some_and(answers) && mana <= open
        });
        f32::from(u8::from(holds))
    } else {
        let shown = state.zone(Zone::Hand(player)).iter();
        let shown = shown.filter(|id| seen.visible(**id)).count();
        1.0 - (1.0 - guard.min(1.0)).powf(count(hidden - shown.min(hidden)))
    };
    note! { reads,
        guard = guard;
        guard_open = guard * (count(open) / 3.0).min(1.0);
    }
}

/// The points of the evaluation that make one of the number read of the answers held.
const HELD: f32 = 15.0;

/// What the answers in the hand of `side`, the seat's own, are worth to the evaluation.
pub fn held_worth(side: &Side) -> f64 {
    const AT: usize = at("own_held");
    f64::from(side.reads[AT] * HELD)
}

/// What the seat's own hand holds.
fn own_hand(seen: &Seen<'_>, bodies: &[Body], reads: &mut [f32; READS]) {
    let mine = |body: &&Body| body.controller == seen.seat() && body.source;
    let sources = bodies.iter().filter(mine).count();
    let (mut lands, mut spells, mut castable, mut cost, mut answers) = (0, 0, 0, 0, 0);
    let mut best = 0;
    for id in seen.own_hand() {
        let Some(card) = seen.card(*id) else {
            continue;
        };
        if card.types.contains(&CardType::Land) {
            lands += 1;
            continue;
        }
        let mana = seen.mana_value(*id);
        let fits = usize::try_from(mana).unwrap_or(usize::MAX) <= sources + 1;
        spells += 1;
        castable += usize::from(fits);
        cost += mana;
        let does = traits(card);
        let spot = does.removal && !does.permanent;
        let stops = does.wipe || does.counter || spot || does.fog || does.burn;
        answers += usize::from(stops && !does.trick);
        if fits {
            best = best.max(mana);
        }
    }
    let held = held_interaction(seen, bodies, 1.0);
    note! { reads,
        own = 1.0;
        own_lands = count(lands) / 4.0;
        own_spells = count(spells) / 5.0;
        own_castable = count(castable) / 4.0;
        own_cost = small(f64::from(cost.min(60))) / 15.0;
        own_held = small(held.min(80.0)) / HELD;
        own_answers = count(answers) / 3.0;
        own_no_land = f32::from(u8::from(lands == 0 && sources < 5));
        own_best = small(f64::from(best.min(12))) / 6.0;
    }
}

/// Whose turn it is, and how many turns off the others are.
fn turns(seen: &Seen<'_>, sides: &mut [Side]) {
    let turn = seen.turn();
    let order = seen.state().turn_order_from(turn.active());
    let done = after_combat(turn.step());
    let others = count(order.len().saturating_sub(1).max(1));
    for side in sides {
        let away = order.iter().position(|player| *player == side.player);
        let now = seen.is_active(side.player);
        let away = away.unwrap_or(0);
        note! { side.reads,
            to_move = f32::from(u8::from(now && !done));
            moved = f32::from(u8::from(now && done));
            turns_away = count(away) / others;
        }
    }
}

/// The attacks to come between every two sides, as shares of the life they meet.
fn attacks(seen: &Seen<'_>, bodies: &[Body], sides: &mut [Side]) {
    let teams: Vec<u32> = sides.iter().map(|side| seen.team_of(side.player)).collect();
    let life: Vec<f32> = sides
        .iter()
        .map(|side| whole(seen.life(side.player).max(1)))
        .collect();
    let mut out = vec![[0.0_f32; 3]; sides.len()];
    let mut back = vec![[0.0_f32; 3]; sides.len()];
    let field = Field::new(seen, bodies);
    for (from, attackers) in teams.iter().enumerate() {
        for (to, defender) in teams.iter().enumerate() {
            // A team attacks once.
            let first = teams.iter().position(|team| team == attackers) == Some(from);
            if attackers == defender || !first {
                continue;
            }
            let dealt = whole(field.pressure(*attackers, *defender).max(0));
            let share = (dealt / life[to]).min(1.5);
            let kills = f32::from(u8::from(dealt >= life[to]));
            for (kept, side) in [(&mut out, from), (&mut back, to)] {
                kept[side][0] = kept[side][0].max(share);
                kept[side][1] = (kept[side][1] + share).min(3.0);
                kept[side][2] += kills;
            }
        }
    }
    for (side, (out, back)) in sides.iter_mut().zip(out.into_iter().zip(back)) {
        note! { side.reads,
            hits_hardest = out[0];
            hits_all = out[1];
            kills = out[2];
            hit_hardest = back[0];
            hit_by_all = back[1];
            killed = back[2];
        }
    }
}

/// How much of each side's peril none of the others is likely to answer.
fn answered(sides: &mut [Side]) {
    const GUARD: usize = at("guard_open");
    const PERIL: usize = at("near_peril");
    let guards: Vec<f32> = sides.iter().map(|side| side.reads[GUARD]).collect();
    for (place, side) in sides.iter_mut().enumerate() {
        let others = guards.iter().enumerate().filter(|(at, _)| *at != place);
        let open: f32 = others.map(|(_, guard)| 1.0 - guard).product();
        let peril = side.reads[PERIL];
        note! { side.reads, near_unanswered = peril * open; }
    }
}

/// Each side's share of all the board and of all the power, beside an even one.
fn shares(sides: &mut [Side]) {
    const WORTHS: [usize; 3] = [at("creature_worth"), at("other_worth"), at("engines")];
    const POWER: usize = at("power");
    let even = 1.0 / count(sides.len().max(1));
    let board = |side: &Side| {
        1.0 + 40.0 * side.reads[WORTHS[0]]
            + 20.0 * (side.reads[WORTHS[1]] + side.reads[WORTHS[2]]).max(0.0)
    };
    let power = |side: &Side| 1.0 + 15.0 * side.reads[POWER];
    let boards: f32 = sides.iter().map(board).sum();
    let powers: f32 = sides.iter().map(power).sum();
    for side in sides {
        let (own_board, own_power) = (board(side) / boards, power(side) / powers);
        note! { side.reads,
            share_board = own_board - even;
            share_power = own_power - even;
        }
    }
}
