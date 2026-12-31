//! A position as the files of `who_wins` hold it: what one seat reads of the table, what today's evaluation says and who
//! won in the end.

use std::io::{self, Read, Write};
use std::path::Path;

use mtg_core::ids::PlayerId;
use mtg_testkit::brain::winner::{READS, Side, Table};

/// What kind of table a game was played at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Kind {
    #[default]
    Duel,
    PilotDuel,
    ComboDuel,
    Pod,
    PilotPod,
    ComboPod,
    MixedPod,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Duel,
        Kind::PilotDuel,
        Kind::ComboDuel,
        Kind::Pod,
        Kind::PilotPod,
        Kind::ComboPod,
        Kind::MixedPod,
    ];

    /// Whether two sit at it.
    pub fn duel(self) -> bool {
        matches!(self, Kind::Duel | Kind::PilotDuel | Kind::ComboDuel)
    }
}

/// A position as one seat reads it.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub seed: u64,
    pub kind: Kind,
    pub level: u8,
    pub pilot: Option<u8>,
    /// The turn, and the last one of the game.
    pub turn: u32,
    pub turns: u32,
    pub round: u32,
    /// The seat that reads, and whether it knows every list.
    pub seat: u8,
    pub open: bool,
    /// Whether the combat of the turn is over.
    pub after: bool,
    pub commanders: bool,
    pub winner: u8,
    /// `eval::evaluate` of the seat.
    pub evaluation: f32,
    /// Each player in the game: the seat, `threat::danger` and what the model reads.
    pub sides: Vec<(u8, f32, [f32; READS])>,
}

impl Row {
    /// The table the model reads.
    pub fn table(&self) -> Table {
        Table {
            sides: self
                .sides
                .iter()
                .map(|(seat, _, reads)| Side {
                    player: PlayerId::from_index(usize::from(*seat)),
                    reads: *reads,
                })
                .collect(),
            round: self.round,
            commanders: self.commanders,
        }
    }

    /// The place of the winner among the sides.
    pub fn won(&self) -> usize {
        self.place(self.winner)
    }

    /// The place of the seat that reads among the sides.
    pub fn own(&self) -> usize {
        self.place(self.seat)
    }

    /// The place of `seat` among the sides.
    pub fn place(&self, seat: u8) -> usize {
        self.sides.iter().position(|side| side.0 == seat).unwrap()
    }
}

/// Writes `row` to `out`.
pub fn write(out: &mut impl Write, row: &Row) -> io::Result<()> {
    out.write_all(&row.seed.to_le_bytes())?;
    for number in [row.turn, row.turns, row.round] {
        out.write_all(&number.to_le_bytes())?;
    }
    out.write_all(&[
        row.kind as u8,
        row.level,
        row.pilot.unwrap_or(255),
        row.seat,
        u8::from(row.open),
        u8::from(row.after),
        u8::from(row.commanders),
        row.winner,
        row.sides.len() as u8,
    ])?;
    out.write_all(&row.evaluation.to_le_bytes())?;
    for (seat, danger, reads) in &row.sides {
        out.write_all(&[*seat])?;
        for number in std::iter::once(danger).chain(reads) {
            out.write_all(&number.to_le_bytes())?;
        }
    }
    Ok(())
}

/// The rows of the file at `path`; the last one is left out where the file ends within it.
pub fn rows(path: &Path) -> Vec<Row> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let mut from = bytes.as_slice();
    let mut rows = Vec::new();
    while let Some(row) = one(&mut from) {
        // The winner is always among the sides that are still in the game.
        rows.push(row);
    }
    rows
}

/// The next `N` bytes of `from`.
fn take<const N: usize>(from: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = from.split_first_chunk::<N>()?;
    *from = rest;
    Some(*head)
}

fn one(from: &mut &[u8]) -> Option<Row> {
    let seed = u64::from_le_bytes(take(from)?);
    let [turn, turns, round] = [
        u32::from_le_bytes(take(from)?),
        u32::from_le_bytes(take(from)?),
        u32::from_le_bytes(take(from)?),
    ];
    let [
        kind,
        level,
        pilot,
        seat,
        open,
        after,
        commanders,
        winner,
        sides,
    ] = take::<9>(from)?;
    let evaluation = f32::from_le_bytes(take(from)?);
    let mut read = Vec::with_capacity(usize::from(sides));
    for _ in 0..sides {
        let [seat] = take::<1>(from)?;
        let danger = f32::from_le_bytes(take(from)?);
        let mut reads = [0.0; READS];
        for slot in &mut reads {
            *slot = f32::from_le_bytes(take(from)?);
        }
        read.push((seat, danger, reads));
    }
    Some(Row {
        seed,
        kind: Kind::ALL[usize::from(kind)],
        level,
        pilot: (pilot != 255).then_some(pilot),
        turn,
        turns,
        round,
        seat,
        open: open != 0,
        after: after != 0,
        commanders: commanders != 0,
        winner,
        evaluation,
        sides: read,
    })
}
