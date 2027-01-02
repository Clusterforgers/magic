//! Goal: no card asks one player for a second target as a question of its own where the first answer has no bearing on it,
//! cast, activated or triggered (CR 601.2c, 602.2b, 603.3d); `WALK_REPORT=<path>` lists every question that follows
//! another, by its cause, for `research/once.md`.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_testkit::once::{Cause, Play};
use rstest::rstest;

use crate::pool::{PARTS, part, report};
use crate::walk::counted;

/// The cards whose second target hangs on the first: on who controls or owns it, on what it shares with it, or on a
/// player whose cards, permanents or face it must be. What may be chosen is known only after the first answer.
const ON_THE_FIRST: &[&str] = &[
    "Bioshift",
    "Bond of Passion",
    "Breaking of the Fellowship",
    "Cease // Desist",
    "Chandra, Pyromaster",
    "Chaotic Transformation",
    "Daring Thief",
    "Drafna's Restoration",
    "Dwell on the Past",
    "Emptiness",
    "Fiery Justice",
    "Gaea's Blessing",
    "Gauntlets of Chaos",
    "Goblin Welder",
    "Hag Hedge-Mage",
    "Krosan Reclamation",
    "Legerdemain",
    "Loaming Shaman",
    "Magma Opus",
    "Memory's Journey",
    "Mutiny",
    "Noggle Hedge-Mage",
    "Nullmage Advocate",
    "Ordruun Mentor",
    "Primitive Justice",
    "Pulsemage Advocate",
    "Quandrix Command",
    "Reap",
    "Rhino, Terrible Trampler",
    "Rise from the Wreck",
    "Rite of Renewal",
    "Role Reversal",
    "Searing Blaze",
    "Secret Tunnel",
    "Self-Destruct",
    "Shifting Loyalties",
    "Simic Guildmage",
    "Soul of Shandalar",
    "Soulblade Renewer",
    "Spawnbroker",
    "Stream of Consciousness",
    "The Fall of Kroog",
    "Uldaros Theorix",
    "Urgent Necropsy",
    "Witness the Future",
];

/// The questions of `card` that follow another with nothing learnt between, each once with how often it came.
fn following(card: &Arc<CardDefinition>) -> Vec<String> {
    let mut causes: BTreeMap<String, usize> = BTreeMap::new();
    for one in counted(card) {
        let (before, after) = (&one.before, &one.after);
        let said = format!(
            "{}\t{:?}\t{:?}\t{} > {}\t{} > {}",
            one.joined.unwrap_or("-"),
            one.cause,
            after.play,
            before.kind,
            after.kind,
            before.words,
            after
                .pays
                .map_or_else(|| after.words.clone(), |pays| format!("{pays:?}"))
        );
        *causes.entry(said).or_default() += 1;
    }
    causes
        .into_iter()
        .map(|(said, times)| format!("{}\t{times}\t{said}", card.name))
        .collect()
}

/// The targets `card` asks for one question after another although no answer bears on the next.
fn apart(card: &Arc<CardDefinition>) -> Vec<String> {
    if ON_THE_FIRST.contains(&card.name.as_str()) {
        return Vec::new();
    }
    let mut found: Vec<String> = counted(card)
        .iter()
        .filter(|one| {
            one.joined.is_none()
                && one.after.kind == "choose-targets"
                && one.before.kind == "choose-targets"
                && matches!(one.cause, Cause::TargetsThenTargets | Cause::Again)
                && one.after.play != Play::Resolution
        })
        .map(|one| format!("{}: {} > {}", card.name, one.before.words, one.after.words))
        .collect();
    found.sort();
    found.dedup();
    found
}

#[rstest]
fn targets_are_one_question(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    if std::env::var_os("WALK_REPORT").is_some() {
        let found: Vec<String> = cards.iter().flat_map(following).collect();
        report("once", at, cards.len(), &found);
        return;
    }
    let found: Vec<String> = cards.iter().flat_map(apart).collect();
    assert!(
        found.is_empty(),
        "targets asked one after another; join them in `resolve/as_one.rs`, or name the card in `ON_THE_FIRST` if the \
         second hangs on the first:\n{}",
        found.join("\n")
    );
}
