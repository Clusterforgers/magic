//! The subtypes of the game, so that a capitalized word in a clause can be told from a name.

/// The words after the dash of the type lines of creatures, artifacts, enchantments, lands and
/// spells in the Oracle data, sorted (a two-word type such as "Time Lord" is two entries).
const SUBTYPES: [&str; 457] = [
    "Adventure",
    "Advisor",
    "Aenar",
    "Aetherborn",
    "Alicorn",
    "Alien",
    "Ally",
    "Andorian",
    "Android",
    "Angel",
    "Antelope",
    "Ape",
    "Arcane",
    "Archer",
    "Archon",
    "Armadillo",
    "Armored",
    "Art",
    "Artificer",
    "Artist",
    "Assassin",
    "Assembly-Worker",
    "Astartes",
    "Athlete",
    "Atog",
    "Attraction",
    "Aura",
    "Aurochs",
    "Autobot",
    "Avatar",
    "Azra",
    "Background",
    "Badger",
    "Bajoran",
    "Barbarian",
    "Bard",
    "Barnyard",
    "Basilisk",
    "Bat",
    "Bear",
    "Beast",
    "Beaver",
    "Beeble",
    "Beholder",
    "Berserker",
    "Betazoid",
    "Bird",
    "Bison",
    "Blood",
    "Boar",
    "Bobblehead",
    "Bolian",
    "Book",
    "Borg",
    "Boxer",
    "Brainiac",
    "Bringer",
    "Brushwagg",
    "Bureaucrat",
    "C'tan",
    "Caitian",
    "Camel",
    "Capybara",
    "Cardassian",
    "Carrier",
    "Cartouche",
    "Case",
    "Cat",
    "Cave",
    "Centaur",
    "Cephalid",
    "Chameleon",
    "Champion",
    "Chef",
    "Chicken",
    "Child",
    "Chimera",
    "Chorus",
    "Citizen",
    "Clamfolk",
    "Class",
    "Cleric",
    "Cloud",
    "Clown",
    "Clue",
    "Cockatrice",
    "Communicator",
    "Construct",
    "Contraption",
    "Cow",
    "Coward",
    "Coyote",
    "Crab",
    "Crocodile",
    "Curse",
    "Custodes",
    "Cyberman",
    "Cyborg",
    "Cyclops",
    "Dalek",
    "Dauthi",
    "Deer",
    "Demigod",
    "Demon",
    "Desert",
    "Designer",
    "Detective",
    "Devil",
    "Dinosaur",
    "Djinn",
    "Doctor",
    "Dog",
    "Donkey",
    "Dragon",
    "Drake",
    "Dreadnought",
    "Drix",
    "Drone",
    "Druid",
    "Dryad",
    "Dwarf",
    "Echidna",
    "Edosian",
    "Efreet",
    "Egg",
    "El-Aurian",
    "Elder",
    "Eldrazi",
    "Elemental",
    "Elephant",
    "Elf",
    "Elk",
    "Elves",
    "Employee",
    "Equipment",
    "Eternal",
    "Etiquette",
    "Excalbian",
    "Eye",
    "Faerie",
    "Ferengi",
    "Ferret",
    "Fire",
    "Fish",
    "Flagbearer",
    "Food",
    "Forest",
    "Fortification",
    "Fox",
    "Fractal",
    "Frog",
    "Fungus",
    "Gamer",
    "Gamma",
    "Gargoyle",
    "Gate",
    "Giant",
    "Giraffe",
    "Gith",
    "Glimmer",
    "Gnoll",
    "Gnome",
    "Goat",
    "Goblin",
    "God",
    "Golem",
    "Gorgon",
    "Gorn",
    "Grandchild",
    "Gremlin",
    "Griffin",
    "Guest",
    "Gus",
    "Hag",
    "Halfling",
    "Hamster",
    "Harpy",
    "Hatificer",
    "Hawk",
    "Head",
    "Hedgehog",
    "Hellion",
    "Hero",
    "Hippo",
    "Hippogriff",
    "Hirogen",
    "Homarid",
    "Homunculus",
    "Horror",
    "Horse",
    "Human",
    "Hydra",
    "Hyena",
    "Illusion",
    "Illyrian",
    "Imp",
    "Incarnation",
    "Incubator",
    "Infinity",
    "Inhuman",
    "Inkling",
    "Inquisitor",
    "Insect",
    "Island",
    "Jackal",
    "Jellyfish",
    "Judge",
    "Juggernaut",
    "Kangaroo",
    "Kavu",
    "Kelpien",
    "Key",
    "Killbot",
    "Kirin",
    "Kithkin",
    "Klingon",
    "Knight",
    "Koala",
    "Kobold",
    "Kor",
    "Kraken",
    "Kree",
    "Lady",
    "Lair",
    "Lamia",
    "Lammasu",
    "Lander",
    "Lanthanite",
    "Leech",
    "Lemur",
    "Lesson",
    "Leviathan",
    "Lhurgoyf",
    "Licid",
    "Lizard",
    "Lobster",
    "Locus",
    "Lord",
    "Luxior",
    "Mammoth",
    "Manticore",
    "Masticore",
    "Medusan",
    "Melkotian",
    "Mercenary",
    "Merfolk",
    "Metathran",
    "Mime",
    "Mine",
    "Minion",
    "Minotaur",
    "Mite",
    "Mole",
    "Monger",
    "Mongoose",
    "Monk",
    "Monkey",
    "Moogle",
    "Moonfolk",
    "Mount",
    "Mountain",
    "Mouse",
    "Mummy",
    "Mutant",
    "Myr",
    "Mystic",
    "Na'kuhl",
    "Nautilus",
    "Necron",
    "Nephilim",
    "Nightmare",
    "Nightstalker",
    "Ninja",
    "Noble",
    "Noggle",
    "Nomad",
    "Nymph",
    "Ocampa",
    "Octopus",
    "Officer",
    "Ogre",
    "Omen",
    "Omenpath",
    "Ooze",
    "Orc",
    "Orgg",
    "Orion",
    "Otter",
    "Ouphe",
    "Ox",
    "Oyster",
    "Pangolin",
    "Paratrooper",
    "Peasant",
    "Pegasus",
    "Penguin",
    "Performer",
    "Pest",
    "Phelddagrif",
    "Phoenix",
    "Phyrexian",
    "Pilot",
    "Pirate",
    "Plains",
    "Plan",
    "Planet",
    "Plant",
    "Platypus",
    "Pony",
    "Porcupine",
    "Possum",
    "Power-Plant",
    "Powerstone",
    "Praetor",
    "Primarch",
    "Processor",
    "Proper",
    "Q",
    "Qu",
    "Quest",
    "Rabbit",
    "Raccoon",
    "Ranger",
    "Rat",
    "Realm",
    "Rebel",
    "Reflection",
    "Rhino",
    "Rigger",
    "Robot",
    "Rogue",
    "Role",
    "Romulan",
    "Room",
    "Rune",
    "Sable",
    "Saga",
    "Salamander",
    "Samurai",
    "Sand",
    "Saproling",
    "Satyr",
    "Scarecrow",
    "Scientist",
    "Scion",
    "Scorpion",
    "Scout",
    "Seal",
    "Serpent",
    "Servo",
    "Shade",
    "Shaman",
    "Shapeshifter",
    "Shark",
    "Sheep",
    "Shi'ar",
    "Ship",
    "Shrine",
    "Siren",
    "Skeleton",
    "Skrull",
    "Skunk",
    "Slith",
    "Sliver",
    "Sloth",
    "Slug",
    "Snail",
    "Snake",
    "Soldier",
    "Soltari",
    "Sorcerer",
    "Spacecraft",
    "Spawn",
    "Specter",
    "Spellshaper",
    "Sphere",
    "Sphinx",
    "Spider",
    "Spike",
    "Spirit",
    "Splinter",
    "Sponge",
    "Spuzzem",
    "Spy",
    "Squid",
    "Squirrel",
    "Starfish",
    "Stone",
    "Surrakar",
    "Survivor",
    "Swamp",
    "Symbiote",
    "Synth",
    "Talosian",
    "Tamarian",
    "Tellarite",
    "Thalakos",
    "The",
    "Tholian",
    "Thopter",
    "Thrull",
    "Tiefling",
    "Time",
    "Tosk",
    "Tower",
    "Town",
    "Townsfolk",
    "Toy",
    "Trap",
    "Treasure",
    "Tree",
    "Treefolk",
    "Tribble",
    "Trill",
    "Trilobite",
    "Triskelavite",
    "Troll",
    "Turtle",
    "Tyranid",
    "Ulamog's",
    "Unicorn",
    "Urza's",
    "Utrom",
    "Vampire",
    "Vampyre",
    "Varmint",
    "Vau-N'Akat",
    "Vedalken",
    "Vehicle",
    "Vengeance",
    "Villain",
    "Volver",
    "Vorta",
    "Vulcan",
    "Waiter",
    "Wall",
    "Walrus",
    "Warlock",
    "Warrior",
    "Weasel",
    "Weird",
    "Werewolf",
    "Whale",
    "Wizard",
    "Wolf",
    "Wolverine",
    "Wombat",
    "Worm",
    "Wraith",
    "Wrenn",
    "Wrestler",
    "Wurm",
    "Xindi",
    "Yeti",
    "Zombie",
    "Zonian",
    "Zubera",
];

/// Whether the two names, in order, are one land of two words ("Urza's Mine"), which the tokenizer reads as two names.
pub fn is_two_word_land(first: &str, second: &str) -> bool {
    mtg_core::card::Subtype(format!("{first} {second}"))
        .two_word_land()
        .is_some()
}

/// The creature types, sorted: the subtypes that are neither land types nor other non-creature types. "Time Lord" is one
/// type of two words (CR 205.3m).
pub fn creature_types() -> Vec<&'static str> {
    SUBTYPES
        .iter()
        .copied()
        .filter(|word| mtg_core::card::Subtype((*word).to_owned()).is_creature_type())
        .filter(|word| *word != "Lord")
        .map(|word| if word == "Time" { "Time Lord" } else { word })
        .collect()
}

/// Whether the word is a subtype, as it is written (capitalized).
pub fn is_subtype(word: &str) -> bool {
    SUBTYPES.binary_search(&word).is_ok()
}

/// The subtypes whose plural is not the singular with an "s": the plural of each.
const IRREGULAR_PLURALS: [(&str, &str); 13] = [
    ("Cyclops", "Cyclopes"),
    ("Dwarf", "Dwarves"),
    ("Elf", "Elves"),
    ("Fungus", "Fungi"),
    ("Hero", "Heroes"),
    ("Homunculus", "Homunculi"),
    ("Locus", "Loci"),
    ("Mouse", "Mice"),
    ("Ox", "Oxen"),
    ("Pegasus", "Pegasi"),
    ("Thief", "Thieves"),
    ("Werewolf", "Werewolves"),
    ("Wolf", "Wolves"),
];

/// The subtypes written the same in the plural.
const SAME_PLURAL: [&str; 22] = [
    "Aetherborn",
    "Aurochs",
    "Dauthi",
    "Deer",
    "Djinn",
    "Eldrazi",
    "Equipment",
    "Fish",
    "Kavu",
    "Kithkin",
    "Kor",
    "Merfolk",
    "Moonfolk",
    "Myr",
    "Nephilim",
    "Plains",
    "Samurai",
    "Sheep",
    "Soltari",
    "Spacecraft",
    "Thalakos",
    "Treefolk",
];

/// A subtype in the plural, the way a rules text writes a group of them ("Heroes", "Elves", "Spies", "Foxes").
pub fn plural_subtype(singular: &str) -> String {
    if SAME_PLURAL.contains(&singular) {
        return singular.to_owned();
    }
    if let Some((_, plural)) = IRREGULAR_PLURALS.iter().find(|(one, _)| *one == singular) {
        return (*plural).to_owned();
    }
    if let Some(stem) = singular.strip_suffix('y')
        && !stem.ends_with(['a', 'e', 'i', 'o', 'u'])
    {
        return format!("{stem}ies");
    }
    if singular.ends_with(['s', 'x', 'z']) || singular.ends_with("ch") || singular.ends_with("sh") {
        return format!("{singular}es");
    }
    format!("{singular}s")
}

/// The subtype a plural names, when the plural is that of a subtype `known` accepts: only a word that
/// `plural_subtype` writes from the subtype is read, so a rendering reads back as what it was.
pub fn singular_subtype(word: &str, known: impl Fn(&str) -> bool) -> Option<String> {
    let mut candidates = vec![word.to_owned()];
    candidates.extend(
        IRREGULAR_PLURALS
            .iter()
            .filter(|(_, plural)| *plural == word)
            .map(|(one, _)| (*one).to_owned()),
    );
    if let Some(stem) = word.strip_suffix("ies") {
        candidates.push(format!("{stem}y"));
    }
    for suffix in ["es", "s"] {
        if let Some(stem) = word.strip_suffix(suffix) {
            candidates.push(stem.to_owned());
        }
    }
    candidates
        .into_iter()
        .find(|one| known(one) && plural_subtype(one) == word)
}

#[cfg(test)]
mod tests {
    //! Goal: the subtype list stays sorted and holds the types the readers rely on and none of the names that look like them.
    use super::*;
    use rstest::rstest;

    #[test]
    fn the_list_is_sorted_and_free_of_duplicates() {
        assert!(SUBTYPES.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[rstest]
    #[case::two_words("Time Lord", true)]
    #[case::its_second_word("Lord", false)]
    #[case::its_first_word("Time", false)]
    #[case::one_word("Merfolk", true)]
    #[case::a_land_type("Forest", false)]
    #[case::an_artifact_type("Equipment", false)]
    fn the_creature_types_are_whole(#[case] word: &str, #[case] listed: bool) {
        assert_eq!(creature_types().contains(&word), listed);
    }

    #[rstest]
    #[case("Clue")]
    #[case("Treasure")]
    #[case("Food")]
    #[case("Soldier")]
    #[case("Elf")]
    #[case("Goblin")]
    #[case("Aura")]
    #[case("Equipment")]
    #[case("Vehicle")]
    #[case("Merfolk")]
    #[case("Spirit")]
    #[case("Romulan")]
    #[case("Borg")]
    fn the_types_the_readers_use_are_subtypes(#[case] word: &str) {
        assert!(is_subtype(word));
    }

    #[rstest]
    #[case("Goblin", "Goblins")]
    #[case("Hero", "Heroes")]
    #[case("Elf", "Elves")]
    #[case("Wolf", "Wolves")]
    #[case("Werewolf", "Werewolves")]
    #[case("Dwarf", "Dwarves")]
    #[case("Spy", "Spies")]
    #[case("Mercenary", "Mercenaries")]
    #[case("Donkey", "Donkeys")]
    #[case("Fox", "Foxes")]
    #[case("Sphinx", "Sphinxes")]
    #[case("Octopus", "Octopuses")]
    #[case("Leech", "Leeches")]
    #[case("Fungus", "Fungi")]
    #[case("Mouse", "Mice")]
    #[case("Plains", "Plains")]
    #[case("Fish", "Fish")]
    #[case("Samurai", "Samurai")]
    #[case("Nephilim", "Nephilim")]
    #[case("Treefolk", "Treefolk")]
    #[case("Aetherborn", "Aetherborn")]
    #[case("Equipment", "Equipment")]
    #[case("Armadillo", "Armadillos")]
    #[case("Spacecraft", "Spacecraft")]
    #[case("Klingon", "Klingons")]
    fn plurals_are_written_as_rules_text_writes_them(#[case] one: &str, #[case] many: &str) {
        assert_eq!(plural_subtype(one), many);
        assert_eq!(singular_subtype(many, is_subtype).as_deref(), Some(one));
    }

    #[test]
    fn every_subtype_of_the_list_reads_back_from_its_plural() {
        for one in SUBTYPES {
            let many = plural_subtype(one);
            assert_eq!(
                singular_subtype(&many, is_subtype).as_deref(),
                Some(one),
                "{one} -> {many}"
            );
        }
    }

    #[rstest]
    #[case("Elfs")]
    #[case("Goblinss")]
    #[case("Heroees")]
    #[case("Zorks")]
    #[case("Creatures")]
    #[case("Wolfs")]
    #[case("Mouses")]
    fn a_plural_that_is_not_one_of_a_subtype_is_not_read(#[case] word: &str) {
        assert_eq!(singular_subtype(word, is_subtype), None);
    }

    #[test]
    fn a_subtype_the_caller_knows_is_read_in_the_plural() {
        let known = |word: &str| word == "Gizmo" || word == "Gadfly";
        assert_eq!(singular_subtype("Gizmos", known).as_deref(), Some("Gizmo"));
        assert_eq!(
            singular_subtype("Gadflies", known).as_deref(),
            Some("Gadfly")
        );
        assert_eq!(singular_subtype("Widgets", known), None);
    }

    #[rstest]
    #[case("Commander")]
    #[case("Draw")]
    #[case("clue")]
    #[case("Goblins")]
    #[case("Sol")]
    #[case("")]
    fn other_words_are_not(#[case] word: &str) {
        assert!(!is_subtype(word));
    }
}
