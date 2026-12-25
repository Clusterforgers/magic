//! Cards a check is wrong about, or whose fault no rule can mend yet, each with the reason.

/// The face, words of the finding it is excused from, and why.
pub(super) const EXCEPTIONS: &[(&str, &str, &str)] = &[
    (
        "Dark Intimations",
        "loyalty counter",
        "no rule gives a spell another counter than +1/+1 as it enters: docs/cards-backlog.md",
    ),
    (
        "Red Herring",
        "exchange/exchanges",
        "the rules are those of another card of the name: docs/cards-backlog.md",
    ),
    (
        "Red Herring",
        "cost {1}{U}",
        "the rules are those of another card of the name: docs/cards-backlog.md",
    ),
    (
        "Draugr Necromancer",
        "as though it were mana",
        "mana from snow sources: docs/cards-backlog.md",
    ),
    (
        "Scaled Destruction",
        "the stat",
        "small, medium and large are power and toughness together",
    ),
    (
        "Theros Charm",
        "the stat",
        "its modes are the names of cards",
    ),
    (
        "Call from the Grave",
        "the stat",
        "the casting cost of an old text",
    ),
    (
        "Zimone, All-Questioning",
        "the rules have the number",
        "the primes are written out, the text says \"prime\"",
    ),
    (
        "Release",
        "number 5",
        "the five sacrifices are listed one by one",
    ),
    (
        "Susan Foreman",
        "number two",
        "`PlaneswalkLookTwo` has the two in its name",
    ),
    (
        "Volatile Chimera",
        "number three",
        "a draft rule, which has the three",
    ),
    (
        "Druidic Satchel",
        "under your control",
        "the card comes from your own library",
    ),
    (
        "Agency Outfitter",
        "number 2",
        "two named cards, each listed",
    ),
    (
        "Happily Ever After",
        "number 11",
        "five colors and six card types in one sum",
    ),
    ("Hedron Alignment", "number 4", "four zones, each listed"),
    (
        "Moment of Truth",
        "number 2",
        "the two cards left of three are looked at again",
    ),
    ("Planequake", "number 10", "a number outside the game"),
    (
        "Return to Dust",
        "you may",
        "`up to one` more target is the choice",
    ),
    ("Kamigawa Charm", "reach", "a word of a card's name"),
    ("Sift Through Sands", "reach", "a word of a card's name"),
    (
        "Tarkir Charm",
        "color Red",
        "the mode is another card, given by name",
    ),
    (
        "Rhino's Rampage",
        "fight",
        "no fight tells its excess damage: two strikes at once (docs/cards-backlog.md)",
    ),
    (
        "The Last Agni Kai",
        "fight",
        "no fight tells its excess damage: two strikes at once (docs/cards-backlog.md)",
    ),
    (
        "Johan",
        "tap/taps",
        "vigilance until end of combat stands for the rule (docs/cards-backlog.md)",
    ),
    (
        "Johan",
        "attacking",
        "vigilance until end of combat stands for the rule (docs/cards-backlog.md)",
    ),
    (
        "Johan",
        "Vigilance",
        "vigilance until end of combat stands for the rule (docs/cards-backlog.md)",
    ),
    (
        "Lagrella, the Magpie",
        "under your control",
        "no trigger knows a card as it comes back (docs/cards-backlog.md)",
    ),
    (
        "Lagrella, the Magpie",
        "+1/+1 counter",
        "no trigger knows a card as it comes back (docs/cards-backlog.md)",
    ),
    (
        "Heirloom Epic",
        "cost {4}",
        "`CreaturesHelpPay` has the four",
    ),
    (
        "Warp World",
        "one after the other",
        "the text itself has the enchantments follow",
    ),
    (
        "Whippoorwill",
        "can't be prevented",
        "no rule keeps damage from being moved (docs/cards-backlog.md)",
    ),
];

/// Whether the finding about the face is excused.
pub(super) fn excused(face: &str, finding: &str) -> bool {
    EXCEPTIONS
        .iter()
        .any(|(name, words, _)| *name == face && finding.contains(words))
}
