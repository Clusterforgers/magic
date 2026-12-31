//! The decks of the pods: three printed Commander precons and a person's own list (`tests/fixtures/decks`), and three
//! tuned decks of corpus cards with ramp, engines and blockers.

use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::support::Support;
use mtg_testkit::corpus::corpus;
use mtg_testkit::fixture_decks::fixture_deck;

/// A deck a seat plays.
pub struct Deck {
    pub name: &'static str,
    pub commanders: Vec<Arc<CardDefinition>>,
    pub cards: Vec<Arc<CardDefinition>>,
}

/// The printed precons.
pub const PRECONS: [&str; 3] = [
    "precon_calling_all_angels",
    "precon_tramplesaurus_rex",
    "precon_wretched_ranks",
];

/// A person's own list, the fourth of the pods whose decks are alike.
const OWN: &str = "owner";

/// A tuned deck: its name, commander, basic lands and other cards.
type List = (
    &'static str,
    &'static str,
    [(&'static str, usize); 2],
    &'static str,
);

const TUNED: [List; 3] = [
    (
        "simic ramp",
        "Aesi, Tyrant of Gyre Strait",
        [("Forest", 17), ("Island", 11)],
        "Sol Ring; Arcane Signet; Simic Signet; Fellwar Stone; Cultivate; Kodama's Reach; Rampant Growth; Farseek; \
         Llanowar Elves; Elvish Mystic; Birds of Paradise; Sakura-Tribe Elder; Wood Elves; Solemn Simulacrum; \
         Courser of Kruphix; Azusa, Lost but Seeking; Beast Whisperer; Garruk's Uprising; Elemental Bond; \
         Rhystic Study; Avenger of Zendikar; Hydroid Krasis; Tatyova, Benthic Druid; Rampaging Baloths; \
         Wall of Blossoms; Coiling Oracle; Eternal Witness; Mulldrifter; Counterspell; Beast Within; \
         Reclamation Sage; Cyclonic Rift; Growth Spiral; Uro, Titan of Nature's Wrath; Seedborn Muse; Risen Reef; \
         Mystic Confluence; Exploration; Burgeoning; Propaganda; Fog Bank; Thran Dynamo; Prime Speaker Zegana; \
         Harmonize; Return of the Wildspeaker; Rishkar's Expertise; Overwhelming Stampede; End-Raze Forerunners; \
         Zendikar Resurgent; Tireless Tracker; Tireless Provisioner; Springbloom Druid; Yavimaya Dryad; \
         Deep Forest Hermit; Verdant Force; Tendershoot Dryad; Mycoloth; Toski, Bearer of Secrets; \
         Kami of Whispered Hopes; Unnatural Growth; Hullbreaker Horror; The Great Henge; \
         Command Tower; Exotic Orchard; Temple of Mystery; Simic Growth Chamber; Hinterland Harbor; \
         Evolving Wilds; Terramorphic Expanse; Reliquary Tower; War Room",
    ),
    (
        "orzhov engines",
        "Teysa Karlov",
        [("Swamp", 14), ("Plains", 13)],
        "Sol Ring; Arcane Signet; Orzhov Signet; Fellwar Stone; Talisman of Hierarchy; Mind Stone; Thought Vessel; \
         Skullclamp; Solemn Simulacrum; Smothering Tithe; Esper Sentinel; Land Tax; Phyrexian Arena; \
         Morbid Opportunist; Welcoming Vampire; Blood Artist; Zulaport Cutthroat; Bastion of Remembrance; \
         Grave Pact; Viscera Seer; Carrion Feeder; Ophiomancer; Grave Titan; Gray Merchant of Asphodel; \
         Syr Konrad, the Grim; Mirkwood Bats; Anointed Procession; Divine Visitation; Cathars' Crusade; \
         Mondrak, Glory Dominus; Adeline, Resplendent Cathar; Felidar Retreat; Luminarch Ascension; Karmic Guide; \
         Ghostly Prison; Wall of Reverence; Swords to Plowshares; Path to Exile; Generous Gift; Feed the Swarm; \
         Go for the Throat; Toxic Deluge; Austere Command; Wrath of God; Night's Whisper; Sign in Blood; \
         Village Rites; Deadly Dispute; Victimize; Reanimate; Animate Dead; Massacre Wurm; Exquisite Blood; \
         Elspeth, Storm Slayer; Midnight Reaper; Grim Haruspex; Falkenrath Noble; Knight of the White Orchid; \
         Braids, Arisen Nightmare; Ogre Slumlord; Mentor of the Meek; \
         Command Tower; Exotic Orchard; Temple of Silence; Orzhov Basilica; Isolated Chapel; Shineshadow Snarl; \
         Evolving Wilds; Terramorphic Expanse; High Market; War Room",
    ),
    (
        "golgari value",
        "Meren of Clan Nel Toth",
        [("Forest", 15), ("Swamp", 12)],
        "Sol Ring; Arcane Signet; Fellwar Stone; Talisman of Resilience; Cultivate; Kodama's Reach; Rampant Growth; \
         Farseek; Llanowar Elves; Elvish Mystic; Birds of Paradise; Sakura-Tribe Elder; Wood Elves; \
         Solemn Simulacrum; Springbloom Druid; Yavimaya Dryad; Yavimaya Elder; Courser of Kruphix; Beast Whisperer; \
         Garruk's Uprising; Elemental Bond; Phyrexian Arena; Morbid Opportunist; Skullclamp; Blood Artist; \
         Zulaport Cutthroat; Bastion of Remembrance; Grave Pact; Viscera Seer; Carrion Feeder; Ophiomancer; \
         Grave Titan; Gray Merchant of Asphodel; Syr Konrad, the Grim; Eternal Witness; Reclamation Sage; \
         Wall of Blossoms; Avenger of Zendikar; Rampaging Baloths; Massacre Wurm; Tendershoot Dryad; Mycoloth; \
         Verdant Force; Deep Forest Hermit; Beast Within; Putrefy; Feed the Swarm; Go for the Throat; Toxic Deluge; \
         Reanimate; Animate Dead; Victimize; Living Death; Buried Alive; Harmonize; Night's Whisper; \
         Return of the Wildspeaker; Overwhelming Stampede; Tireless Provisioner; Tireless Tracker; \
         Plaguecrafter; Exploration; \
         Command Tower; Exotic Orchard; Golgari Rot Farm; Llanowar Wastes; Woodland Cemetery; Evolving Wilds; \
         Terramorphic Expanse; High Market; War Room",
    ),
];

/// A list of the fixtures as printed.
fn printed(name: &'static str) -> Deck {
    let deck = fixture_deck(name).unwrap();
    Deck {
        name,
        commanders: deck.commanders,
        cards: deck.cards,
    }
}

/// A tuned deck: its cards that the engine plays whole and basic lands up to 99.
fn built((name, leader, basics, list): &List) -> Deck {
    let corpus = corpus().unwrap();
    let whole = |card: &str| {
        let is = corpus
            .support(card)
            .is_ok_and(|read| read.support == Support::Verified);
        if !is {
            eprintln!("{name}: {card} left out");
        }
        is
    };
    assert!(whole(leader), "{leader} does not play");
    let mut cards: Vec<Arc<CardDefinition>> = list
        .split("; ")
        .map(str::trim)
        .filter(|card| whole(card))
        .map(|card| corpus.card(card).unwrap())
        .collect();
    let mut lands = basics
        .iter()
        .flat_map(|(land, copies)| std::iter::repeat_n(*land, *copies))
        .chain(basics.iter().map(|(land, _)| *land).cycle());
    while cards.len() < 99 {
        cards.push(corpus.card(lands.next().unwrap()).unwrap());
    }
    Deck {
        name,
        commanders: vec![corpus.card(leader).unwrap()],
        cards,
    }
}

/// The printed precons and the own list after them.
pub fn alike() -> &'static [Deck] {
    static DECKS: OnceLock<Vec<Deck>> = OnceLock::new();
    DECKS.get_or_init(|| PRECONS.into_iter().chain([OWN]).map(printed).collect())
}

/// The tuned decks.
pub fn tuned() -> &'static [Deck] {
    static DECKS: OnceLock<Vec<Deck>> = OnceLock::new();
    DECKS.get_or_init(|| TUNED.iter().map(built).collect())
}
