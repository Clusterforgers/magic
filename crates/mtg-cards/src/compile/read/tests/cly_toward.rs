//! Goal: the steps, rules and changes the `cly` writers say (payments, permissions, shields, copies, what something becomes,
//! conditions traded by "instead", modes with more in one case) are written toward the printed clause; another player,
//! object, zone, number, time or order in the clause or in the data is refused, and so is a clause with one word less or one
//! step more.
use rstest::rstest;

use super::*;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::the_next_damage_of_a_creature(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"GainLife":{"amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}},{"Shield":{"when":{"Damage":{"source":[{"Is":{"Target":0}}]}},"by":"PreventNext","duration":"UntilEndOfTurn"}}]}}"#,
    "You gain life equal to target creature's power. The next time that creature would deal damage this turn, prevent that damage.",
    &[
        ("next time", "second time"),
        ("that creature would deal", "~ would deal"),
        ("this turn", "this combat"),
        ("target creature's", "target player's"),
        (", prevent that damage", ", prevent 1 of that damage"),
    ],
    &[
        (r#"[{"Is":{"Target":0}}]"#, r#"["This"]"#),
        (r#""PreventNext""#, r#""Prevent""#),
        ("UntilEndOfTurn", "UntilEndOfCombat"),
    ],
)]
#[case::damage_doubled_to_a_player(
    r#"{"Replacement":{"when":{"Damage":{"to":"AttachedPlayer"}},"by":{"Multiply":2}}}"#,
    "If a source would deal damage to enchanted player, it deals double that damage to that player instead.",
    &[
        ("enchanted player", "you"),
        ("double", "triple"),
        ("a source", "a source you control"),
        ("to that player", "to you"),
    ],
    &[
        (r#""AttachedPlayer""#, r#""You""#),
        (r#"{"Multiply":2}"#, r#"{"Multiply":3}"#),
    ],
)]
#[case::combat_damage_prevented(
    r#"{"Replacement":{"when":{"Damage":{"source":[{"Type":"Creature"},"Blocking","Tapped"],"combat":true}},"by":"Prevent"}}"#,
    "Prevent all combat damage that would be dealt by blocking creatures that are tapped.",
    &[
        ("combat damage", "damage"),
        ("blocking", "attacking"),
        ("tapped", "untapped"),
        ("dealt by", "dealt to"),
    ],
    &[
        (r#""Blocking""#, r#""Attacking""#),
        (r#","combat":true"#, ""),
    ],
)]
#[case::any_number_of_players_each(
    r#"{"Loyalty":{"cost":{"Minus":7},"targets":[{"what":"Player","bounds":{"min":0,"max":{"Players":"EachPlayer"}}}],"effects":[{"Draw":{"who":{"Target":0},"count":20}}]}}"#,
    "−7: Any number of target players each draw twenty cards.",
    &[
        ("Any number of target players", "Any number of target opponents"),
        ("Any number of target players each", "Target player"),
        ("Any number of", "Up to two"),
        ("twenty", "ten"),
        ("draw", "discard"),
    ],
    &[
        (r#""Players":"EachPlayer""#, r#""Players":"Opponents""#),
        (r#""count":20"#, r#""count":2"#),
        (r#""max":{"Players":"EachPlayer"}"#, r#""max":2"#),
        (r#""Draw""#, r#""Mill""#),
    ],
)]
#[case::damage_shared_out(
    r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":0,"max":{"Sum":[{"Players":"EachPlayer"},{"Count":[]}]}},"divide":"X"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"Divided"}}]}}"#,
    "~ deals X damage divided as you choose among any number of targets.",
    &[
        ("any number of targets", "up to two targets"),
        ("any number of targets", "any number of target creatures"),
        (" X damage", " 2 damage"),
        ("divided as you choose among", "to"),
    ],
    &[
        (r#""divide":"X""#, r#""divide":2"#),
        (r#""AnyTarget""#, r#""Player""#),
        (r#""Players":"EachPlayer""#, r#""Players":"Opponents""#),
    ],
)]
#[case::a_share_fixed_while_cast(
    r#"{"Spell":{"targets":[{"what":"AnyTarget","bounds":{"min":0,"max":{"Count":[{"Subtype":"Mountain"},{"ControlledBy":"You"}]}},"divide":{"Count":[{"Subtype":"Mountain"},{"ControlledBy":"You"}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":"Divided"}}]}}"#,
    "~ deals X damage divided as you choose among any number of targets, where X is the number of Mountains you control as you cast this spell.",
    &[
        ("Mountains", "Islands"),
        ("you control", "an opponent controls"),
        ("any number of", "up to three"),
    ],
    &[
        (r#""divide":{"Count":[{"Subtype":"Mountain"}"#, r#""divide":{"Count":[{"Subtype":"Forest"}"#),
        (r#""max":{"Count":[{"Subtype":"Mountain"}"#, r#""max":{"Count":[{"Subtype":"Forest"}"#),
    ],
)]
#[case::an_event_until_end_of_turn(
    r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"DelayedTrigger":{"when":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"EachPlayer","combat":true}},"once":false,"until":"UntilEndOfTurn","effects":[{"PutCounters":{"on":"This","counter":"loyalty"}}]}}]}}"#,
    "+1: Until end of turn, whenever a creature you control deals combat damage to a player, put a loyalty counter on ~.",
    &[
        ("Until end of turn", "Until your next turn"),
        ("whenever", "when"),
        ("combat damage", "damage"),
        ("a creature you control", "a creature"),
        ("to a player", "to an opponent"),
        ("on ~", "on that creature"),
    ],
    &[
        (r#""once":false"#, r#""once":true"#),
        ("UntilEndOfTurn", "UntilYourNextTurn"),
        (r#","combat":true"#, ""),
        (r#""on":"This""#, r#""on":"Triggering""#),
    ],
)]
#[case::a_card_becomes_a_creature(
    r#"{"Activated":{"cost":[{"PayLife":{"Half":{"of":{"Life":"You"},"up":true}}}],"effects":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":4,"toughness":4}},{"SetCreatureTypes":["Phyrexian","Horror"]},{"SetTypes":["Creature"]},{"AddKeyword":"Flying"}],"duration":"Forever"}}]}}"#,
    "Pay half your life, rounded up: This enchantment becomes a 4/4 Phyrexian Horror creature with flying.",
    &[
        ("4/4", "4/5"),
        ("Phyrexian Horror", "Horror"),
        ("with flying", "with flying until end of turn"),
        ("creature with", "creature in addition to its other types with"),
        ("half your life", "your life"),
    ],
    &[
        (r#""Forever""#, r#""UntilEndOfTurn""#),
        (r#""This""#, r#""Attached""#),
        (r#","Horror""#, ""),
        (r#""Flying""#, r#""Reach""#),
    ],
)]
#[case::still_a_planeswalker(
    r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":5,"toughness":5}},{"AddSubtype":"Human"},{"AddSubtype":"Soldier"},{"AddSubtype":"Ally"},{"AddType":"Creature"},{"AddKeyword":"Indestructible"}],"duration":"UntilEndOfTurn"}},{"Shield":{"when":{"Damage":{"to":"This"}},"by":"Prevent","duration":"UntilEndOfTurn"}}]}}"#,
    "+1: Until end of turn, ~ becomes a 5/5 Human Soldier Ally creature with indestructible that's still a planeswalker. Prevent all damage that would be dealt to him this turn.",
    &[
        (" that's still a planeswalker", ""),
        ("5/5", "5/4"),
        ("dealt to him", "dealt by him"),
        ("to him", "to that creature"),
    ],
    &[
        (r#"{"AddType":"Creature"}"#, r#"{"SetTypes":["Creature"]}"#),
        (r#"{"AddSubtype":"Ally"},"#, ""),
        (r#""duration":"UntilEndOfTurn"}},{"Shield""#, r#""duration":"Forever"}},{"Shield""#),
    ],
)]
#[case::a_size_and_a_color(
    r#"{"Activated":{"cost":"{2}{U}","condition":{"Compare":{"left":{"Count":["This",{"Not":{"HasKeyword":"Defender"}}]},"op":"Ge","right":1}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":5,"toughness":4}},{"SetColors":["Blue"]}],"duration":"Forever"}}]}}"#,
    "{2}{U}: This creature becomes blue and has base power and toughness 5/4. Activate only if this creature doesn't have defender.",
    &[
        ("blue", "green"),
        ("5/4", "4/5"),
        ("doesn't have", "has"),
        ("has base power", "loses base power"),
    ],
    &[
        (r#"["Blue"]"#, r#"["Blue","Green"]"#),
        (r#""Forever""#, r#""UntilEndOfTurn""#),
        (r#"{"Not":{"HasKeyword":"Defender"}}"#, r#"{"HasKeyword":"Defender"}"#),
    ],
)]
#[case::all_other_types_lost(
    r#"{"Static":{"affected":"Attached","mods":[{"SetTypes":["Enchantment"]}]}}"#,
    "Enchanted permanent is an enchantment and loses all other card types.",
    &[
        (" and loses all other card types", " in addition to its other types"),
        ("an enchantment", "an artifact"),
        (" card types", " creature types"),
        ("loses all", "loses no"),
    ],
    &[
        (r#"{"SetTypes":["Enchantment"]}"#, r#"{"AddType":"Enchantment"}"#),
        (r#""Attached""#, r#""This""#),
    ],
)]
#[case::copies_made(
    r#"{"Loyalty":{"cost":{"Minus":5},"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"RemoveSupertype":"Legendary"}]}},"count":2}}]}}"#,
    "−5: Create two tokens that are copies of ~, except they're not legendary.",
    &[
        ("two tokens", "three tokens"),
        ("copies of ~", "copies of that creature"),
        ("they're not legendary", "they're legendary"),
        ("tokens", "tapped tokens"),
    ],
    &[
        (r#""count":2"#, r#""count":3"#),
        (r#"{"RemoveSupertype":"Legendary"}"#, r#"{"AddSupertype":"Legendary"}"#),
        (r#""of":"This""#, r#""of":"Triggering""#),
    ],
)]
#[case::a_copy_with_exceptions(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0},"except":[{"AddKeyword":"Flying"},{"RemoveSupertype":"Legendary"}]}},"as":"token"}}]}}"#,
    "Create a token that's a copy of target creature you control, except the token has flying and it isn't legendary.",
    &[
        ("target creature you control", "target creature"),
        ("flying", "reach"),
        (" and it isn't legendary", ""),
        ("has flying", "is 1/1"),
    ],
    &[
        (r#""Flying""#, r#""Haste""#),
        (r#",{"RemoveSupertype":"Legendary"}"#, ""),
        (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#),
    ],
)]
#[case::a_copy_as_it_enters(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsCopy":{"of":["EnteredThisTurn"]}}}}"#,
    "You may have this creature enter as a copy of any permanent that entered this turn.",
    &[
        ("permanent", "creature"),
        ("that entered this turn", "that attacked this turn"),
        ("You may have this creature enter", "This creature enters"),
    ],
    &[
        (r#""EnteredThisTurn""#, r#""EnteredThisTurn","Tapped""#),
    ],
)]
#[case::what_deals_damage_becomes_a_copy(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":{"Each":[{"Type":"Creature"}]},"combat":true}},"effects":[{"BecomeCopy":{"what":"Triggering","of":"This","duration":"Forever"}}]}}"#,
    "Whenever this creature deals combat damage to a creature, that creature becomes a copy of this creature.",
    &[
        ("that creature becomes a copy of this creature", "this creature becomes a copy of that creature"),
        ("combat damage", "damage"),
        ("to a creature", "to a player"),
        ("a copy of this creature", "a copy of this creature until end of turn"),
    ],
    &[
        (r#""what":"Triggering","of":"This""#, r#""what":"This","of":"Triggering""#),
        (r#""Forever""#, r#""UntilEndOfTurn""#),
    ],
)]
#[case::cast_while_it_stays_exiled(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Not":{"Type":"Land"}}]}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"who":{"OwnerOf":{"Bound":"exiled"}},"what":[{"Not":{"Type":"Land"}}],"from":"Exile","free":true,"only":{"Bound":"exiled"}}},"duration":"Forever"}}]}}"#,
    "Exile target nonland permanent. For as long as that card remains exiled, its owner may cast it without paying its mana cost.",
    &[
        ("its owner may", "you may"),
        (" without paying its mana cost", ""),
        ("cast it", "play it"),
        ("For as long as that card remains exiled", "Until end of turn"),
        ("nonland", "noncreature"),
    ],
    &[
        (r#""free":true,"#, ""),
        (r#"{"OwnerOf":{"Bound":"exiled"}}"#, r#"{"ControllerOf":{"Bound":"exiled"}}"#),
        (r#""Forever""#, r#""UntilEndOfTurn""#),
    ],
)]
#[case::cast_from_among_them(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Exile":{"what":{"Each":[{"Type":"Creature"},{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]},"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"what":[{"Not":{"Type":"Land"}}],"from":"Exile","only":{"Bound":"exiled"},"spend_as":"AnyType"}},"duration":"Forever"}}]}}"#,
    "Exile all creature cards from target player's graveyard. You may cast spells from among those cards for as long as they remain exiled, and mana of any type can be spent to cast them.",
    &[
        ("You may cast", "You may play"),
        ("any type", "any color"),
        ("creature cards", "cards"),
        ("target player's", "your"),
        ("for as long as they remain exiled", "until end of turn"),
    ],
    &[
        (r#""AnyType""#, r#""AnyColor""#),
        (r#""Forever""#, r#""UntilEndOfTurn""#),
        (r#""MayCast":{"#, r#""MayCast":{"free":true,"#),
        (r#"{"OwnedBy":{"Target":0}}"#, r#"{"OwnedBy":"You"}"#),
    ],
)]
#[case::a_spell_cast_at_once(
    r#"{"Activated":{"cost":[{"Waterbend":5},"Tap"],"effects":[{"CastFromZone":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]},"free":true,"spell":[{"Not":{"Type":"Creature"}}]}}]}}"#,
    "Waterbend {5}, {T}: You may cast a noncreature spell from your hand without paying its mana cost.",
    &[
        ("noncreature", "creature"),
        ("your hand", "your graveyard"),
        (" without paying its mana cost", ""),
        ("a noncreature spell", "that spell"),
    ],
    &[
        (r#"{"Not":{"Type":"Creature"}}"#, r#"{"Type":"Creature"}"#),
        (r#""free":true,"#, ""),
        (r#""Hand""#, r#""Graveyard""#),
    ],
)]
#[case::what_was_not_cast_does_damage(
    r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"ExileTop":{"as":"exiled"}},{"CastFromZone":{"what":{"Bound":"exiled"},"otherwise":[{"DealDamage":{"to":"Opponents","amount":2}}]}}]}}"#,
    "+1: Exile the top card of your library. You may cast that card. If you don't, ~ deals 2 damage to each opponent.",
    &[
        ("If you don't", "If you do"),
        ("each opponent", "each player"),
        ("deals 2", "deals 3"),
        ("the top card", "the top two cards"),
    ],
    &[
        (r#""to":"Opponents""#, r#""to":"EachPlayer""#),
    ],
)]
#[case::the_cast_spell_is_exiled(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Mill":{"who":{"Target":0},"count":9}},{"CastFromZone":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Graveyard"}]},"free":true,"spell":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"as":"cast"}},{"Shield":{"when":{"ZoneChange":{"what":[{"In":"Stack"},{"Is":{"Bound":"cast"}}],"from":"Stack","to":"Graveyard"}},"by":{"MoveTo":"Exile"},"duration":"Forever"}}]}}"#,
    "Target opponent mills nine cards, then you may cast an instant or sorcery spell from that player's graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead.",
    &[
        ("exile it instead", "return it to your hand instead"),
        ("Target opponent mills", "You mill"),
        ("that player's graveyard", "your graveyard"),
        ("nine", "ten"),
        (" without paying its mana cost", ""),
    ],
    &[
        (r#"{"MoveTo":"Exile"}"#, r#"{"MoveTo":"Hand"}"#),
        (r#""to":"Graveyard""#, r#""to":"Hand""#),
        (r#"{"Is":{"Bound":"cast"}}"#, r#"{"ControlledBy":"You"}"#),
    ],
)]
#[case::a_step_paid_to_avoid(
    r#"{"Triggered":{"when":{"SpellCast":{"by":"Opponents"}},"effects":[{"Pay":{"who":{"ControllerOf":"Triggering"},"cost":[{"Discard":{}}],"unpaid":[{"LoseLife":{"who":"Triggering","amount":5}}]}}]}}"#,
    "Whenever an opponent casts a spell, that player loses 5 life unless they discard a card.",
    &[
        ("unless they discard", "unless you discard"),
        ("that player loses", "you lose"),
        ("5 life", "4 life"),
        ("a card.", "two cards."),
        ("an opponent", "a player"),
    ],
    &[
        (r#""unpaid""#, r#""paid""#),
        (r#""who":{"ControllerOf":"Triggering"},"#, ""),
        (r#"{"LoseLife":{"who":"Triggering","amount":5}}"#, r#"{"LoseLife":{"amount":5}}"#),
    ],
)]
#[case::a_spell_countered_unless(
    r#"{"Triggered":{"when":{"SpellCast":{"what":["This"]}},"from":"Stack","effects":[{"Pay":{"cost":[{"Sacrifice":{"filter":[{"Type":"Land"}]}}],"unpaid":[{"Counter":{"what":"Triggering"}}]}}]}}"#,
    "When you cast this spell, counter it unless you sacrifice a land.",
    &[
        ("a land", "two lands"),
        ("a land", "a creature"),
        ("counter it", "sacrifice it"),
        ("you sacrifice", "that player sacrifices"),
    ],
    &[
        (r#""unpaid""#, r#""paid""#),
        (r#""Sacrifice":{"filter":[{"Type":"Land"}]"#, r#""Sacrifice":{"filter":[{"Type":"Land"}],"count":2"#),
    ],
)]
#[case::damage_taken_to_avoid(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Pay":{"who":{"Target":0},"cost":[{"DamageToYou":4}],"unpaid":[{"Discard":{"who":{"Target":0},"count":2,"random":true}}]}}]}}"#,
    "Target player discards two cards at random unless that player has ~ deal 4 damage to them.",
    &[
        ("two cards at random", "two cards"),
        ("4 damage", "2 damage"),
        ("that player has", "you have"),
        ("Target player", "Target opponent"),
    ],
    &[
        (r#","random":true"#, ""),
        (r#""DamageToYou":4"#, r#""PayLife":4"#),
        (r#""who":{"Target":0},"count""#, r#""count""#),
    ],
)]
#[case::a_hand_discarded_and_drawn(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer"}},"effects":[{"Discard":{"who":"Triggering","count":{"Count":[{"In":"Hand"},{"OwnedBy":"Triggering"}]},"as":"discarded"}},{"Draw":{"who":"Triggering","count":{"Count":[{"Is":{"Bound":"discarded"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}]}}}]}}"#,
    "Whenever this creature deals damage to a player, that player discards all the cards in their hand, then draws that many cards.",
    &[
        ("discards all the cards in their hand", "discards a card"),
        ("then draws", "then you draw"),
        ("that many cards", "that many cards plus one"),
        ("deals damage", "deals combat damage"),
        ("their hand", "your hand"),
    ],
    &[
        (r#""Draw":{"who":"Triggering","#, r#""Draw":{"#),
        (r#""Discard":{"who":"Triggering","#, r#""Discard":{"#),
        (r#""to":"EachPlayer""#, r#""to":"EachPlayer","combat":true"#),
    ],
)]
#[case::one_of_the_drawn_cards(
    r#"{"Activated":{"cost":["Tap",{"Discard":{"filter":[{"Color":"Black"}]}}],"effects":[{"Draw":{"count":2,"as":"drawn"}},{"Discard":{"filter":[{"Is":{"Bound":"drawn"}}]}}]}}"#,
    "{T}, Discard a black card: Draw two cards, then discard one of them.",
    &[
        ("one of them", "a card"),
        ("one of them", "two of them"),
        ("a black card", "a card"),
        ("Draw two", "Draw three"),
    ],
    &[
        (r#"[{"Is":{"Bound":"drawn"}}]"#, "[]"),
        (r#""count":2"#, r#""count":3"#),
    ],
)]
#[case::a_step_done_x_times(
    r#"{"Spell":{"effects":[{"RepeatWhile":{"condition":{"Compare":{"left":0,"op":"Ge","right":0}},"effects":[{"Proliferate":{}}],"most":100,"times":"X"}}]}}"#,
    "Proliferate X times.",
    &[
        (" X times", ""),
        ("X times", "twice"),
        ("Proliferate", "Investigate"),
    ],
    &[
        (r#""times":"X""#, r#""times":2"#),
    ],
)]
#[case::life_for_each_tapped_creature(
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"Untapped"]},"count":{"min":0,"max":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"},"Untapped"]}},"as":"tap"}},{"Tap":{"what":{"Bound":"tap"},"as":"tapped2"}},{"GainLife":{"amount":{"Times":{"by":4,"of":{"Count":[{"Is":{"Bound":"tapped2"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}]}}}}}]}}"#,
    "Tap any number of untapped creatures you control. You gain 4 life for each creature tapped this way.",
    &[
        ("4 life", "3 life"),
        ("tapped this way", "you control"),
        ("Tap", "Untap"),
        ("any number of", "two"),
        ("creatures you control", "creatures"),
    ],
    &[
        (r#""by":4"#, r#""by":5"#),
        (r#"{"Is":{"Bound":"tapped2"}}"#, r#"{"Type":"Creature"}"#),
    ],
)]
#[case::life_gained_or_lost(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"Compare":{"left":{"Sum":[{"Tallied":{"who":"You","what":"LifeGainedTotal"}},{"Tallied":{"who":"You","what":"LifeLost"}}]},"op":"Ge","right":1}},"effects":[{"Surveil":{}}]}}"#,
    "At the beginning of your end step, if you gained or lost life this turn, surveil 1.",
    &[
        ("gained or lost", "gained and lost"),
        ("gained or lost", "gained"),
        ("you gained", "an opponent gained"),
        ("surveil 1", "surveil 2"),
        ("your end step", "each end step"),
    ],
    &[
        (r#""what":"LifeLost""#, r#""what":"Scried""#),
        (r#""right":1"#, r#""right":2"#),
        (r#",{"Tallied":{"who":"You","what":"LifeLost"}}"#, ""),
    ],
)]
#[case::two_spells_cast(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":2}},"condition":{"Compare":{"left":{"When":{"condition":{"Compare":{"left":{"Tally":{"event":"SpellCast","who":"EachPlayer","filter":[{"ControlledBy":"You"}]}},"op":"Ge","right":2}},"then":1,"otherwise":0}},"op":"Ge","right":1}}}}"#,
    "This creature enters with two +1/+1 counters on it if you've cast two or more spells this turn.",
    &[
        ("two or more spells", "three or more spells"),
        ("you've cast", "an opponent has cast"),
        ("with two", "with one"),
        ("if you've", "unless you've"),
    ],
    &[
        (r#""op":"Ge","right":2"#, r#""op":"Ge","right":3"#),
        (r#"{"ControlledBy":"You"}"#, r#"{"ControlledBy":"Opponents"}"#),
        (r#""count":2"#, r#""count":1"#),
    ],
)]
#[case::two_events_of_one_thing(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"Attacks":{"what":["This"]}}]},"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":1}}],"effects":[{"If":{"condition":{"Compare":{"left":{"CountOf":{"of":{"Target":0},"filter":["Suspected"]}},"op":"Eq","right":1}},"then":[{"Exile":{"what":{"Target":0}}}],"otherwise":[{"Suspect":{"what":{"Target":0}}}]}}]}}"#,
    "Whenever ~ enters or attacks, choose up to one target creature. If it's suspected, exile it. Otherwise, suspect it.",
    &[
        ("enters or attacks", "enters"),
        ("enters or attacks", "attacks or dies"),
        ("up to one target creature", "target creature"),
        ("exile it. Otherwise, suspect it", "suspect it. Otherwise, exile it"),
    ],
    &[
        (r#"{"Attacks":{"what":["This"]}}"#, r#"{"Attacks":{"what":[{"Type":"Creature"}]}}"#),
        (r#""to":"Battlefield""#, r#""from":"Battlefield""#),
    ],
)]
#[case::a_party_changes_the_step(
    r#"{"Triggered":{"when":{"Batch":{"AllPlayers":{"DealsDamage":{"source":[{"Type":"Creature"},{"ControlledBy":"You"}],"to":"EachPlayer","combat":true}}}},"effects":[{"If":{"condition":{"Compare":{"left":{"Party":"You"},"op":"Eq","right":4}},"then":[{"Draw":{"count":3}}],"otherwise":[{"Draw":{}},{"Discard":{}}]}}]}}"#,
    "Whenever one or more creatures you control deal combat damage to one or more players, draw a card, then discard a card. If you have a full party, instead draw three cards.",
    &[
        ("instead draw three", "also draw three"),
        ("draw three cards", "draw two cards"),
        ("to one or more players", "to one or more opponents"),
        ("one or more creatures", "a creature"),
        ("draw a card, then discard a card", "discard a card, then draw a card"),
    ],
    &[
        (r#""op":"Eq","right":4"#, r#""op":"Ge","right":3"#),
        (r#"{"Draw":{"count":3}}"#, r#"{"Draw":{"count":4}}"#),
        (r#","combat":true"#, ""),
    ],
)]
#[case::a_kicked_number(
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Search":{"of":{"Target":0},"filter":[],"count":{"min":0,"max":{"When":{"condition":"Kicked","then":15,"otherwise":3}}},"as":"found"}},{"Exile":{"what":{"Bound":"found"}}},{"Shuffle":{"who":{"Target":0}}}]}}"#,
    "Search target player's library for up to three cards, exile them, then that player shuffles. If this spell was kicked, instead search that player's library for up to fifteen cards, exile them, then that player shuffles.",
    &[
        ("fifteen", "ten"),
        ("up to three", "three"),
        ("was kicked", "wasn't kicked"),
        ("If this spell was kicked, instead", "If this spell was kicked,"),
    ],
    &[
        (r#""then":15,"otherwise":3"#, r#""then":3,"otherwise":15"#),
        (r#""condition":"Kicked""#, r#""condition":"YourTurn""#),
    ],
)]
#[case::each_opponent_may_avoid(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"RepeatEach":{"over":"Opponents","as":"each","effects":[{"Pay":{"who":{"Bound":"each"},"cost":[{"Discard":{"count":{"When":{"condition":{"Monarch":"You"},"then":2,"otherwise":1}}}}],"unpaid":[{"LoseLife":{"who":{"Bound":"each"},"amount":{"When":{"condition":{"Monarch":"You"},"then":6,"otherwise":3}}}}]}}]}}]}}"#,
    "At the beginning of your upkeep, each opponent loses 3 life unless they discard a card. If you're the monarch, instead each opponent loses 6 life unless they discard two cards.",
    &[
        ("loses 6 life", "loses 5 life"),
        ("discard two cards", "discard three cards"),
        ("If you're the monarch", "If you're not the monarch"),
        ("each opponent loses 3", "each player loses 3"),
    ],
    &[
        (r#""over":"Opponents""#, r#""over":"EachPlayer""#),
        (r#""then":2,"otherwise":1"#, r#""then":1,"otherwise":2"#),
        (r#""then":6"#, r#""then":7"#),
    ],
)]
#[case::only_on_your_turn(
    r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Subtype":"Mount"},{"Subtype":"Vehicle"}]},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Hexproof"}],"condition":"YourTurn"}}"#,
    "During your turn, Mounts and Vehicles you control have hexproof.",
    &[
        ("During your turn", "During each opponent's turn"),
        ("Mounts and Vehicles", "Mounts"),
        ("hexproof", "shroud"),
        ("you control", "you own"),
    ],
    &[
        (r#""YourTurn""#, r#"{"Not":"YourTurn"}"#),
        (r#","condition":"YourTurn""#, ""),
        (r#""Hexproof""#, r#""Shroud""#),
    ],
)]
#[case::the_first_spell_of_a_kind(
    r#"{"CostModifier":{"applies_to":["Spell",{"Type":"Creature"},{"ControlledBy":"You"}],"change":"Reduce","mana":"{2}","condition":{"Compare":{"left":{"Tally":{"event":"SpellCast","who":"You","filter":[{"Type":"Creature"}]}},"op":"Eq","right":0}}}}"#,
    "The first creature spell you cast each turn costs {2} less to cast.",
    &[
        ("first", "second"),
        ("creature spell", "spell"),
        ("each turn", "this turn"),
        ("less", "more"),
        ("you cast", "your opponents cast"),
    ],
    &[
        (r#""right":0"#, r#""right":1"#),
        (r#""Reduce""#, r#""Increase""#),
        (r#""filter":[{"Type":"Creature"}]"#, r#""filter":[]"#),
    ],
)]
#[case::no_attack_unless_enough(
    r#"{"Static":{"affected":"This","mods":["CantAttack"],"condition":{"Compare":{"left":{"Count":[{"Subtype":"Island"}]},"op":"Lt","right":5}}}}"#,
    "This creature can't attack unless there are five or more Islands on the battlefield.",
    &[
        ("five or more", "four or more"),
        ("Islands on the battlefield", "Islands you control"),
        ("unless", "as long as"),
        ("attack", "block"),
    ],
    &[
        (r#""op":"Lt""#, r#""op":"Le""#),
        (r#""right":5"#, r#""right":6"#),
        (r#""CantAttack""#, r#""CantBlock""#),
    ],
)]
#[case::found_cards_shared_out(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"count":{"min":0,"max":3},"reveal":true,"as":"found"}},{"Choose":{"from":{"Bound":"found"},"count":{"min":2,"max":2},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":{"Battlefield":{"tapped":true}}}},{"Move":{"what":{"Bound":"rest"},"to":"Hand"}},{"Shuffle":{}}]}}"#,
    "Search your library for up to three basic land cards and reveal them. Put two of them onto the battlefield tapped and the other into your hand, then shuffle.",
    &[
        ("up to three", "up to two"),
        ("two of them", "one of them"),
        ("the other into your hand", "the other into your graveyard"),
        ("battlefield tapped", "battlefield"),
        (" and reveal them", ""),
    ],
    &[
        (r#""reveal":true,"#, ""),
        (r#""tapped":true"#, ""),
        (r#"{"min":2,"max":2}"#, r#"{"min":1,"max":1}"#),
        (r#""what":{"Bound":"rest"}"#, r#""what":{"Bound":"found"}"#),
    ],
)]
#[case::a_coin_flipped(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"FlipCoin":{"lose":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":4}},{"DealDamage":{"to":"EachPlayer","amount":4}}]}}]}}"#,
    "When this creature dies, flip a coin. If you lose the flip, it deals 4 damage to each creature and each player.",
    &[
        ("lose the flip", "win the flip"),
        ("each creature and each player", "each creature"),
        ("4 damage", "5 damage"),
        ("it deals", "you deal"),
    ],
    &[
        (r#""lose":"#, r#""win":"#),
        (r#""to":"EachPlayer""#, r#""to":"Opponents""#),
    ],
)]
#[case::a_counter_put_by_another(
    r#"{"Activated":{"cost":[{"PayLife":1},{"Blight":2}],"timing":"Sorcery","targets":[{"what":"Opponent"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]},"as":"blighted"}},{"PutCounters":{"on":{"Bound":"blighted"},"counter":"-1/-1","count":2}}]}}"#,
    "Pay 1 life, Blight 2: Target opponent blights 2. Activate only as a sorcery.",
    &[
        ("blights 2", "blights 1"),
        ("Target opponent blights", "You blight"),
        ("Target opponent", "Target player"),
        ("Activate only as a sorcery", "Activate only once each turn"),
    ],
    &[
        (r#""who":{"Target":0},"from""#, r#""from""#),
        (r#""count":2}}]"#, r#""count":3}}]"#),
        (r#""-1/-1""#, r#""+1/+1""#),
    ],
)]
#[case::cast_from_the_library_for_a_cost(
    r#"{"Rule":{"rule":{"MayCast":{"what":["TopOfLibrary",{"Not":{"Type":"Land"}}],"from":"Library","additional":[{"Sacrifice":{"filter":[{"Not":{"Type":"Land"}}]}}]}}}}"#,
    "You may cast spells from the top of your library by sacrificing a nonland permanent in addition to paying their other costs.",
    &[
        ("a nonland permanent", "a permanent"),
        ("the top of your library", "your graveyard"),
        (" in addition to paying their other costs", " rather than paying their mana costs"),
        ("cast spells", "play cards"),
        ("sacrificing", "exiling"),
        ("You may", "Once each turn, you may"),
    ],
    &[
        (r#""additional""#, r#""rather""#),
        (r#""TopOfLibrary","#, ""),
        (r#""MayCast":{"#, r#""MayCast":{"free":true,"#),
        (r#""MayCast":{"#, r#""MayCast":{"once":true,"#),
    ],
)]
#[case::once_during_each_of_your_turns(
    r#"{"Rule":{"rule":{"MayCast":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"from":"Graveyard","once":true,"additional":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"riders":["ExiledInstead"]}}}}"#,
    "Once during each of your turns, you may cast an instant or sorcery spell from your graveyard by sacrificing a creature in addition to paying its other costs. If a spell cast this way would be put into your graveyard, exile it instead.",
    &[
        ("Once during each of your turns", "Once each turn"),
        ("Once during each of your turns, you", "You"),
        ("an instant or sorcery", "a creature"),
        ("exile it instead", "return it to your hand instead"),
        ("sacrificing a creature", "sacrificing two creatures"),
        ("its other costs", "its mana cost"),
    ],
    &[
        (r#""once":true,"#, ""),
        (r#""once":true,"#, r#""once":true,"any_turn":true,"#),
        (r#","riders":["ExiledInstead"]"#, ""),
        (r#"["ExiledInstead"]"#, r#"["BottomedInstead"]"#),
    ],
)]
#[case::one_spell_this_turn(
    r#"{"Activated":{"cost":[{"Mana":"{1}{W}"},"Tap"],"effects":[{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Creature"},{"ExiledWith":"This"}],"from":"Exile","free":true,"once":true,"any_turn":true}},"duration":"UntilEndOfTurn"}}]}}"#,
    "{1}{W}, {T}: Until end of turn, you may cast a creature spell from among cards exiled with this artifact without paying its mana cost.",
    &[
        ("a creature spell", "creature spells"),
        ("a creature spell", "a spell"),
        (" without paying its mana cost", ""),
        ("Until end of turn", "Until your next turn"),
        ("exiled with", "that were exiled with"),
    ],
    &[
        (r#","any_turn":true"#, ""),
        (r#""free":true,"#, ""),
        (r#""UntilEndOfTurn""#, r#""Forever""#),
        (r#"{"ExiledWith":"This"}"#, r#"{"In":"Exile"}"#),
    ],
)]
#[case::cast_from_where_it_lies(
    r#"{"AltCast":{"way":"Alternative","cost":[{"Mana":"{3}{R}"},{"ExileFromGraveyard":{"filter":["Other"],"count":4}}],"from":"Graveyard"}}"#,
    "You may cast this card from your graveyard by paying {3}{R} and exiling four other cards from your graveyard rather than paying its mana cost.",
    &[
        ("{3}{R}", "{2}{R}"),
        ("four other cards", "four cards"),
        ("four", "three"),
        ("rather than paying its mana cost", "in addition to paying its other costs"),
        ("your graveyard by", "exile by"),
    ],
    &[
        (r#""count":4"#, r#""count":5"#),
        (r#""Alternative""#, r#""Flashback""#),
        (r#","from":"Graveyard""#, ""),
    ],
)]
#[case::each_mode_another_player(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Modal":{"choose":{"min":1,"max":2},"different_players":true,"modes":[{"targets":[{"what":"Player"}],"effects":[{"CreateToken":{"who":{"Target":0},"token":{"Custom":{"name":"Mutant","colors":["Red"],"types":["Creature"],"subtypes":["Mutant"],"power":2,"toughness":2}}}}]},{"targets":[{"what":"Player"}],"effects":[{"PutCounters":{"on":{"Each":[{"Type":"Creature"},"Other",{"ControlledBy":{"Target":0}}]},"counter":"+1/+1"}}]}]}}]}}"#,
    "When ~ enter, choose one or both. Each mode must target a different player.\n• Target player creates a 2/2 red Mutant creature token.\n• Put a +1/+1 counter on each other creature target player controls.",
    &[
        (" Each mode must target a different player.", ""),
        ("one or both", "one"),
        ("a different player", "a player"),
        ("target player controls", "you control"),
    ],
    &[
        (r#""different_players":true,"#, ""),
        (r#""max":2"#, r#""max":1"#),
    ],
)]
#[case::both_modes_in_one_case(
    r#"{"Spell":{"effects":[{"Modal":{"all_if":{"Compare":{"left":{"Count":["Commander",{"ControlledBy":"You"}]},"op":"Ge","right":1}},"modes":[{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"May":{"who":{"Bound":"p"},"effects":[{"Discard":{"who":{"Bound":"p"},"count":{"Count":[{"In":"Hand"},{"OwnedBy":{"Bound":"p"}}]}}},{"Draw":{"who":{"Bound":"p"},"count":5}}]}}]}}]},{"effects":[{"Continuous":{"affected":{"Each":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"In":"Graveyard"},{"OwnedBy":"You"}]},"mods":[{"AddKeyword":{"Flashback":["OwnManaCost"]}}],"duration":"UntilEndOfTurn"}}]}]}}]}}"#,
    "Choose one. If you control a commander as you cast this spell, you may choose both instead.\n• Each player may discard their hand and draw five cards.\n• Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost.",
    &[
        ("both instead", "any number instead"),
        ("If you control a commander", "If this spell was kicked"),
        ("Choose one", "Choose two"),
        ("you may choose both", "you choose both"),
    ],
    &[
        (r#""Commander""#, r#""Token""#),
        (r#""right":1"#, r#""right":2"#),
    ],
)]
#[case::one_of_two_payments(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Either":{"first":[{"Pay":{"cost":[{"Sacrifice":{"filter":[{"Type":"Artifact"}]}}],"paid":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}],"second":[{"Pay":{"cost":[{"Discard":{}}],"paid":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}]}}]}}"#,
    "Whenever this creature attacks, you may sacrifice an artifact or discard a card. If you do, this creature gets +2/+0 until end of turn.",
    &[
        ("or discard", "and discard"),
        ("an artifact", "a creature"),
        ("a card", "two cards"),
        ("If you do", "When you do"),
        ("you may sacrifice", "sacrifice"),
    ],
    &[
        (r#"{"Discard":{}}"#, r#"{"Discard":{"count":2}}"#),
        (r#""power":2"#, r#""power":3"#),
        (r#""Type":"Artifact""#, r#""Type":"Land""#),
    ],
)]
#[case::one_payment_of_two_then_a_target(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Either":{"first":[{"Pay":{"cost":"{2}{W}","paid":[{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Tap":{"what":{"Target":0}}}]}}]}}],"second":[{"Pay":{"cost":[{"Sacrifice":{"filter":[{"Subtype":"Food"}]}}],"paid":[{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"effects":[{"Tap":{"what":{"Target":0}}}]}}]}}]}}]}}"#,
    "Whenever this creature attacks, you may sacrifice a Food or pay {2}{W}. When you do, tap target creature an opponent controls.",
    &[
        ("When you do", "If you do"),
        ("{2}{W}", "{1}{W}"),
        ("a Food", "an artifact"),
        ("target creature an opponent controls", "target creature"),
    ],
    &[
        (r#""Food""#, r#""Clue""#),
        (r#""cost":"{2}{W}""#, r#""cost":"{W}""#),
        (r#""Tap":{"what":{"Target":0}}"#, r#""Untap":{"what":{"Target":0}}"#),
    ],
)]
#[case::one_of_several_counters(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"SecondMain","whose":"You"}},"if":{"CountOf":{"subject":"This","selector":["Tapped"],"op":"Ge","right":1}},"effects":[{"Either":{"first":[{"PutCounters":{"on":"This","counter":{"Other":"flying"}}}],"second":[{"Either":{"first":[{"PutCounters":{"on":"This","counter":{"Other":"lifelink"}}}],"second":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}]}}]}}"#,
    "At the beginning of your second main phase, if this creature is tapped, put a flying, lifelink, or +1/+1 counter on it.",
    &[
        ("flying, lifelink, or", "flying, or"),
        ("flying", "reach"),
        ("or +1/+1", "and +1/+1"),
        ("on it", "on target creature"),
        ("counter on", "counters on"),
    ],
    &[
        (r#""flying""#, r#""menace""#),
        (r#""counter":"+1/+1""#, r#""counter":"-1/-1""#),
        (r#""on":"This","counter":"+1/+1""#, r#""on":"This","counter":"+1/+1","count":2"#),
    ],
)]
#[case::one_of_several_counters_of_your_choice(
    r#"{"Activated":{"cost":["Tap"],"timing":"Sorcery","targets":[{"what":{"Object":[{"Subtype":"Dinosaur"}]}}],"effects":[{"Either":{"first":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"menace"}}}],"second":[{"Either":{"first":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"trample"}}}],"second":[{"Either":{"first":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"reach"}}}],"second":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"haste"}}}]}}]}}]}}]}}"#,
    "{T}: Put your choice of a reach, menace, trample, or haste counter on target Dinosaur. Activate only as a sorcery.",
    &[
        ("your choice of a", "a random"),
        ("Dinosaur", "creature"),
        ("menace, ", ""),
        ("or haste", "and haste"),
    ],
    &[
        (r#""haste""#, r#""flying""#),
        (r#""Subtype":"Dinosaur""#, r#""Subtype":"Human""#),
    ],
)]
#[case::one_of_several_keywords(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"Pay":{"cost":[{"RemoveCounters":{"counter":{"Other":"oil"}}}],"paid":[{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Either":{"first":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Flying"}],"duration":"UntilEndOfTurn"}}],"second":[{"Either":{"first":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Vigilance"}],"duration":"UntilEndOfTurn"}}],"second":[{"Either":{"first":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Deathtouch"}],"duration":"UntilEndOfTurn"}}],"second":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Lifelink"}],"duration":"UntilEndOfTurn"}}]}}]}}]}}]}}]}}]}}"#,
    "At the beginning of combat on your turn, you may remove an oil counter from this creature. When you do, target creature you control gains your choice of flying, vigilance, deathtouch, or lifelink until end of turn.",
    &[
        ("your choice of ", ""),
        ("or lifelink", "and lifelink"),
        ("deathtouch, ", ""),
        (" until end of turn", ""),
        ("target creature you control", "~"),
    ],
    &[
        (r#""AddKeyword":"Vigilance""#, r#""AddKeyword":"Haste""#),
        (r#""AddKeyword":"Lifelink"}],"duration":"UntilEndOfTurn""#, r#""AddKeyword":"Lifelink"}],"duration":"Forever""#),
    ],
)]
#[case::the_rest_after_a_group(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"LookAtTop":{"count":6,"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Move":{"what":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"},{"Subtype":"Goblin"},{"Compare":{"stat":"ManaValue","op":"Le","to":5}}]},"to":{"Battlefield":{}}}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#,
    "When ~ enters, reveal the top six cards of your library. Put all Goblin creature cards with mana value 5 or less from among them onto the battlefield and the rest on the bottom of your library in a random order.",
    &[
        ("all Goblin", "a Goblin"),
        ("5 or less", "4 or less"),
        ("and the rest", "and those cards"),
        ("Goblin creature", "creature"),
        ("a random order", "any order"),
    ],
    &[
        (r#"{"Subtype":"Goblin"},"#, ""),
        (r#""order":"Random""#, r#""order":"Chosen""#),
        (r#""place":"Bottom""#, r#""place":"Top""#),
        (r#"{"Is":{"Bound":"top"}},{"Type":"Creature"}"#, r#"{"Type":"Creature"}"#),
    ],
)]
#[case::the_rest_but_the_chosen(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"LookAtTop":{"count":6,"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"AnyOf":[{"Subtype":"Assassin"},{"Subtype":"Pirate"},{"Subtype":"Vehicle"}]}]},"as":"kept"}},{"Move":{"what":{"Bound":"kept"},"to":"Hand"}},{"Move":{"what":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}}]},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#,
    "When ~ enters, reveal the top six cards of your library. Put an Assassin, Pirate, or Vehicle card from among them into your hand and the rest on the bottom of your library in a random order.",
    &[
        ("and the rest", "and those cards"),
        ("a random order", "any order"),
        ("into your hand", "onto the battlefield"),
        ("an Assassin", "two Assassin"),
    ],
    &[
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
        (r#""order":"Random""#, r#""order":"Chosen""#),
    ],
)]
#[case::a_time_said_first_for_two_groups(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"mods":[{"ModifyPT":{"power":-1,"toughness":-1}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, creatures you control get +1/+1 and creatures your opponents control get -1/-1.",
    &[
        ("Until end of turn", "Until your next turn"),
        ("your opponents control", "you control"),
        ("-1/-1", "-1/-0"),
        ("Until end of turn, creatures", "Creatures"),
    ],
    &[
        (r#""ControlledBy":"Opponents""#, r#""ControlledBy":"You""#),
        (r#""power":-1,"toughness":-1}}],"duration":"UntilEndOfTurn""#, r#""power":-1,"toughness":-1}}],"duration":"Forever""#),
        (r#""power":-1,"toughness":-1}}],"duration":"UntilEndOfTurn""#, r#""power":-1,"toughness":-1}}],"duration":"UntilYourNextTurn""#),
    ],
)]
#[case::a_time_said_first_for_two_colors(
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"SetColors":["Black"]}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Each":[{"Type":"Land"}]},"mods":[{"SetLandTypes":["Swamp"]}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, all creatures become black and all lands become Swamps.",
    &[
        ("all lands", "all creatures"),
        ("Swamps", "Forests"),
        ("black", "green"),
        ("Until end of turn, all creatures", "All creatures"),
    ],
    &[
        (r#""SetLandTypes":["Swamp"]}],"duration":"UntilEndOfTurn""#, r#""SetLandTypes":["Swamp"]}],"duration":"Forever""#),
        (r#"["Black"]"#, r#"["Black","Red"]"#),
    ],
)]
#[case::what_the_host_must_be(
    r#"{"Static":{"affected":"Attached","mods":[{"SetPT":{"power":4,"toughness":4}},{"AddKeyword":"Reach"},{"AddKeyword":"Haste"},{"AddType":"Creature"},{"AddSubtype":"Elemental"}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Land"}]}}}}"#,
    "Enchanted land is a 4/4 Elemental creature with reach and haste. It's still a land.",
    &[
        ("Enchanted land", "Enchanted creature"),
        ("Enchanted land", "Enchanted permanent"),
        ("It's still a land", "It's no longer a land"),
        ("reach and haste", "reach"),
    ],
    &[
        (r#""selector":[{"Type":"Land"}]"#, r#""selector":[{"Type":"Creature"}]"#),
        (r#""subject":"Attached""#, r#""subject":"This""#),
        (r#"{"AddType":"Creature"}"#, r#"{"SetTypes":["Creature"]}"#),
    ],
)]
#[case::cast_one_from_among_the_milled(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":"Opponent"}],"effects":[{"Mill":{"who":{"Target":0},"count":5,"as":"milled"}},{"CastFromZone":{"what":{"Each":[{"Is":{"Bound":"milled"}},{"AnyOf":[{"In":"Graveyard"},{"In":"Exile"}]}]},"free":true,"spell":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}]}}]}}"#,
    "When this creature enters, target opponent mills five cards. You may cast an instant or sorcery spell from among them without paying its mana cost.",
    &[
        ("an instant or sorcery spell", "an instant spell"),
        ("from among them", "from your graveyard"),
        (" without paying its mana cost", ""),
        ("target opponent mills", "you mill"),
        ("You may cast", "You may play"),
    ],
    &[
        (r#""free":true,"#, ""),
        (r#"{"AnyOf":[{"In":"Graveyard"},{"In":"Exile"}]}"#, r#"{"In":"Hand"}"#),
        (r#"{"Is":{"Bound":"milled"}},"#, ""),
    ],
)]
#[case::cast_one_exiled_with_it(
    r#"{"Activated":{"cost":[{"Mana":"{X}"},"Tap"],"effects":[{"CastFromZone":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"free":true,"spell":[{"Compare":{"stat":"ManaValue","op":"Eq","to":"X"}}]}}]}}"#,
    "{X}, {T}: You may cast a spell with mana value X from among cards exiled with ~ without paying its mana cost.",
    &[
        ("mana value X", "mana value X or less"),
        ("exiled with", "you own exiled with"),
        (" without paying its mana cost", ""),
        ("a spell", "spells"),
    ],
    &[
        (r#""op":"Eq""#, r#""op":"Le""#),
        (r#"{"ExiledWith":"This"},"#, ""),
        (r#""free":true,"#, ""),
    ],
)]
#[case::a_card_sought(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Seek":{"filter":[{"Subtype":"Elf"}]}}]}}"#,
    "When this creature enters, seek an Elf card.",
    &[
        ("an Elf card", "an Elf creature card"),
        ("an Elf card", "two Elf cards"),
        ("seek an Elf card", "search your library for an Elf card"),
        ("seek", "draw"),
    ],
    &[
        (r#""Subtype":"Elf""#, r#""Subtype":"Goblin""#),
        (r#""filter":"#, r#""count":2,"filter":"#),
    ],
)]
#[case::one_kept_and_the_other_put_back(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":1}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":5}},{"LookAtTop":{"count":2,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"as":"kept2","rest_as":"rest3"}},{"Move":{"what":{"Bound":"kept2"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest3"},"to":{"Library":{"place":"Bottom","order":"Chosen"}}}}]}}"#,
    "~ deals 5 damage to up to one target creature. Look at the top two cards of your library. Put one of those cards into your hand and the other on the bottom of your library.",
    &[
        ("the other on the bottom", "the other on top"),
        ("one of those cards", "both of those cards"),
        ("top two", "top three"),
        ("into your hand", "into your graveyard"),
    ],
    &[
        (r#""place":"Bottom""#, r#""place":"Top""#),
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
        (r#""count":2"#, r#""count":3"#),
    ],
)]
#[case::put_there_attacking(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"LookAtTop":{"count":5,"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":3}}]},"count":{"min":0,"max":1},"as":"kept2"}},{"Move":{"what":{"Bound":"kept2"},"to":{"Battlefield":{"tapped":true}},"as":"moved4"}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Bottom","order":"Random"}}}},{"JoinAttack":{"what":{"Bound":"moved4"}}}]}}"#,
    "Whenever ~ attacks, look at the top five cards of your library. You may put a creature card with mana value 3 or less from among them onto the battlefield tapped and attacking. Put the rest on the bottom of your library in a random order.",
    &[
        ("tapped and attacking", "tapped"),
        ("tapped and attacking", "attacking"),
        ("3 or less", "2 or less"),
    ],
    &[
        (r#",{"JoinAttack":{"what":{"Bound":"moved4"}}}"#, ""),
        (r#"{"JoinAttack":{"what":{"Bound":"moved4"}}}"#, r#"{"JoinAttack":{"what":"This"}}"#),
        (r#""tapped":true"#, r#""tapped":false"#),
    ],
)]
#[case::a_step_that_needs_its_target(
    r#"{"Triggered":{"when":{"Chapter":{"number":1}},"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Tap":{"what":{"Target":0}}},{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[],"op":"Ge","right":1}},"then":[{"Continuous":{"affected":{"Target":0},"mods":["DoesntUntap"],"duration":"WhileSourceOnBattlefield"}}]}}]}}"#,
    "I — Tap up to one target creature. It doesn't untap during its controller's untap step for as long as this Saga remains on the battlefield.",
    &[
        ("It doesn't untap", "It untaps"),
        ("for as long as this Saga remains on the battlefield", "for as long as you control this Saga"),
        ("up to one target creature", "up to two target creatures"),
    ],
    &[
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
        (r#""subject":{"Target":0},"selector":[]"#, r#""subject":{"Target":0},"selector":[{"Type":"Artifact"}]"#),
    ],
)]
#[case::a_condition_asked_again(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Distinct":{"of":[{"Subtype":"Demon"},{"ControlledBy":"You"}],"stat":"Name"}},"op":"Ge","right":4}},"effects":[{"If":{"condition":{"Compare":{"left":{"Distinct":{"of":[{"Subtype":"Demon"},{"ControlledBy":"You"}],"stat":"Name"}},"op":"Ge","right":4}},"then":[{"WinGame":{}}]}}]}}"#,
    "At the beginning of your upkeep, if you control four or more Demons with different names, you win the game.",
    &[
        ("four or more Demons", "three or more Demons"),
        (" with different names", ""),
        ("you win the game", "you lose the game"),
        ("if you control", "unless you control"),
    ],
    &[
        (r#""then":[{"WinGame":{}}]"#, r#""otherwise":[{"WinGame":{}}],"then":[]"#),
        (r#""right":4}},"then""#, r#""right":5}},"then""#),
    ],
)]
#[case::two_kinds_of_counters(
    r#"{"Activated":{"cost":"{4}{R}","limit":"PowerUp","effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}},{"PutCounters":{"on":"This","counter":{"Other":"double strike"}}}]}}"#,
    "Power-up — {4}{R}: Put a +1/+1 counter and a double strike counter on ~.",
    &[
        (" and a double strike counter", ""),
        ("double strike", "first strike"),
        ("on ~", "on target creature"),
        ("a +1/+1", "two +1/+1"),
    ],
    &[
        (r#""double strike""#, r#""trample""#),
        (r#""on":"This","counter":"+1/+1""#, r#""on":"This","counter":"+1/+1","count":2"#),
        (r#""counter":"+1/+1""#, r#""counter":"-1/-1""#),
    ],
)]
#[case::a_counter_on_each_of_two(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"PutCounters":{"on":{"Each":[{"Is":{"Target":0}}]},"counter":"+1/+1"}},{"PutCounters":{"on":{"Each":["This"]},"counter":{"Other":"plan"}}}]}}"#,
    "Whenever a land you control enters, put a +1/+1 counter on target creature you control and a plan counter on this enchantment.",
    &[
        ("target creature you control", "target creature"),
        ("a plan counter", "two plan counters"),
        ("a plan counter on this enchantment", "a plan counter on that creature"),
        ("and a plan", "or a plan"),
    ],
    &[
        (r#"{"Is":{"Target":0}}"#, r#""This""#),
        (r#""plan""#, r#""oil""#),
    ],
)]
#[case::searched_in_several_zones(
    r#"{"Activated":{"cost":["Tap",{"Sacrifice":{"filter":[{"Subtype":"Cleric"}],"count":3}}],"effects":[{"Search":{"also":["Graveyard","Hand"],"filter":[{"OwnedBy":"You"},{"Named":"Scion of Darkness"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"If":{"condition":{"Searched":{"zone":"Library"}},"then":[{"Shuffle":{}}]}}]}}"#,
    "{T}, Sacrifice three Clerics: Search your graveyard, hand, and/or library for a card named Scion of Darkness and put it onto the battlefield. If you search your library this way, shuffle.",
    &[
        ("graveyard, hand, and/or library", "library"),
        ("graveyard, hand, and/or library", "graveyard and/or library"),
        ("Scion of Darkness", "Scion of Light"),
        ("If you search your library this way, shuffle", "Then shuffle"),
        ("onto the battlefield", "into your hand"),
    ],
    &[
        (r#"["Graveyard","Hand"]"#, r#"["Graveyard"]"#),
        (r#""Scion of Darkness""#, r#""Dark Supplicant""#),
    ],
)]
#[case::a_library_searched_with_another_zone(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Search":{"also":["Graveyard","Hand"],"filter":[{"Named":"The Spear of Leonidas"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"If":{"condition":{"Searched":{"zone":"Library"}},"then":[{"Shuffle":{}}]}}]}}"#,
    "When ~ enters, search your graveyard, hand, and library for a card named The Spear of Leonidas, put it onto the battlefield, then shuffle.",
    &[
        ("and library", "and/or library"),
        (", then shuffle", ""),
        ("graveyard, hand, and", "graveyard and"),
    ],
    &[
        (r#"["Graveyard","Hand"]"#, r#"["Hand"]"#),
        (r#""to":{"Battlefield":{}}"#, r#""to":"Hand""#),
    ],
)]
#[case::from_either_zone(
    r#"{"Loyalty":{"cost":{"Minus":6},"effects":[{"Choose":{"from":{"Each":[{"Type":"Artifact"},{"OwnedBy":"You"},{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}]},"count":{"min":0,"max":1},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Battlefield":{}}}}]}}"#,
    "−6: You may put an artifact card from your hand or graveyard onto the battlefield.",
    &[
        ("hand or graveyard", "hand"),
        ("hand or graveyard", "hand or library"),
        ("your hand", "a hand"),
        ("You may put", "Put"),
    ],
    &[
        (r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}"#, r#"{"In":"Hand"}"#),
        (r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}"#, r#"{"AnyOf":[{"In":"Hand"},{"In":"Exile"}]}"#),
        (r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#),
    ],
)]
#[case::its_owner_puts_it_second_or_last(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Not":{"Type":"Land"}}]}}],"effects":[{"ChooseValue":{"who":{"OwnerOf":{"Target":0}},"kind":{"Options":["Second from the top","Bottom"]},"as":"way"}},{"If":{"condition":{"ChosenWord":{"name":"way","word":"Bottom"}},"then":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Bottom"}}}}],"otherwise":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":{"Below":1}}}}}]}}]}}"#,
    "The owner of target nonland permanent puts it into their library second from the top or on the bottom.",
    &[
        ("The owner of target", "Target opponent puts target"),
        ("or on the bottom", "or third from the top"),
        ("second from the top", "third from the top"),
        ("their library", "your library"),
        ("nonland permanent", "permanent"),
    ],
    &[
        (r#""Second from the top""#, r#""Top""#),
        (r#"{"Below":1}"#, r#"{"Below":2}"#),
        (r#""who":{"OwnerOf":{"Target":0}}"#, r#""who":{"ControllerOf":{"Target":0}}"#),
        (r#""word":"Bottom""#, r#""word":"Second from the top""#),
        (r#""place":"Bottom""#, r#""place":"Top""#),
    ],
)]
#[case::you_put_it_on_the_end_you_choose(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"In":"Graveyard"}]}}],"effects":[{"ChooseValue":{"kind":{"Options":["Top","Bottom"]},"as":"way"}},{"If":{"condition":{"ChosenWord":{"name":"way","word":"Bottom"}},"then":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Bottom"}}}}],"otherwise":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Top"}}}}]}},{"CreateToken":{"token":{"Custom":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"}]}}}}]}}"#,
    "Put target card from a graveyard on your choice of the top or bottom of its owner's library. Create a 1/1 white Spirit creature token with flying.",
    &[
        ("your choice", "their choice"),
        ("top or bottom", "top"),
        ("its owner's library", "your library"),
        ("a graveyard", "your graveyard"),
    ],
    &[
        (r#""kind":{"Options""#, r#""who":{"OwnerOf":{"Target":0}},"kind":{"Options""#),
        (r#""place":"Top""#, r#""place":{"Below":1}"#),
        (r#""to":{"Library":{"place":"Bottom"}}"#, r#""to":"Hand""#),
    ],
)]
#[case::a_spell_or_a_permanent(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Not":{"Type":"Land"}}},{"Not":{"ControlledBy":"Opponents"}},{"Not":{"In":"Battlefield"}}]}},{"Not":{"AnyOf":[{"Not":"Spell"},{"Not":{"ControlledBy":"Opponents"}}]}}]}]}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
    "Return target spell or nonland permanent an opponent controls to its owner's hand.",
    &[
        ("nonland permanent", "permanent"),
        ("spell or ", ""),
        ("an opponent controls", "you control"),
        ("an opponent controls ", ""),
        ("spell or", "card or"),
        ("to its owner's hand", "to your hand"),
    ],
    &[
        (r#"{"Not":{"AnyOf":[{"Not":"Spell"},{"Not":{"ControlledBy":"Opponents"}}]}}"#, r#""Spell""#),
        (r#"{"Not":{"In":"Battlefield"}}"#, r#"{"Not":{"In":"Graveyard"}}"#),
        (r#"{"Not":{"Not":{"Type":"Land"}}}"#, r#"{"Not":{"Not":{"Type":"Creature"}}}"#),
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
    ],
)]
#[case::a_choice_before_a_sure_change(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Land"},{"ControlledBy":"You"}]}}],"effects":[{"May":{"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":3}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":0,"toughness":0}},{"AddSubtype":"Elemental"},{"AddType":"Creature"},{"AddKeyword":"Haste"}],"duration":"Forever"}}]}}]}}"#,
    "When this creature enters, you may put three +1/+1 counters on target land you control. If you do, that land becomes a 0/0 Elemental creature with haste that's still a land.",
    &[
        ("If you do", "When you do"),
        ("If you do, that", "That"),
        ("three +1/+1", "two +1/+1"),
        ("land you control", "land"),
        ("that's still a land", "that's no longer a land"),
        ("with haste ", ""),
    ],
    &[
        (r#""count":3"#, r#""count":4"#),
        (r#"{"AddType":"Creature"}"#, r#"{"SetTypes":["Creature"]}"#),
        (r#""duration":"Forever""#, r#""duration":"UntilEndOfTurn""#),
        (r#""on":{"Target":0}"#, r#""on":"This""#),
    ],
)]
#[case::a_change_and_its_price_later(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"May":{"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"toughness":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}],"duration":"UntilEndOfTurn"}},{"RepeatEach":{"over":{"Target":0},"as":"pumped","effects":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Sacrifice":{"filter":[{"Is":{"Bound":"pumped"}}],"count":{"Count":[{"Is":{"Bound":"pumped"}}]}}}]}}]}}]}}]}}"#,
    "At the beginning of your upkeep, you may have target creature you control get +X/+X until end of turn, where X is the number of creatures you control. If you do, sacrifice that creature at the beginning of the next end step.",
    &[
        ("If you do", "If you don't"),
        ("the next end step", "your next end step"),
        ("sacrifice that creature", "sacrifice ~"),
        ("you may have target creature you control get", "target creature you control gets"),
    ],
    &[
        (r#""step":"End""#, r#""step":"Upkeep""#),
    ],
)]
#[case::shuffled_if_the_library_was_searched(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Search":{"also":["Graveyard","Hand"],"filter":[{"Subtype":"Aura"},{"OwnedBy":"You"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"BattlefieldAttached":{"to":"This"}}}},{"If":{"condition":{"Searched":{"zone":"Library"}},"then":[{"Shuffle":{}}]}}]}}]}}"#,
    "When this creature enters, you may search your graveyard, hand, and/or library for an Aura card and put it onto the battlefield attached to this creature. If you search your library this way, shuffle.",
    &[
        ("If you search your library this way, shuffle", "Then shuffle"),
        ("your library this way", "your graveyard this way"),
        (", hand, and", ", exile, and"),
        ("attached to this creature", "attached to a creature you control"),
    ],
    &[
        (r#"{"zone":"Library"}"#, r#"{"zone":"Graveyard"}"#),
        (r#""to":"This""#, r#""to":"Attached""#),
    ],
)]
#[case::a_trigger_of_what_was_discarded(
    r#"{"Spell":{"effects":[{"Discard":{"as":"discarded"}},{"Draw":{}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"discarded"},"selector":[{"Not":{"Type":"Land"}}],"op":"Ge","right":1}},"then":[{"Bind":{"what":{"Bound":"discarded"},"as":"when2"}},{"Reflexive":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":{"Stat":{"of":{"Bound":"when2"},"stat":"ManaValue"}}}}]}}]}}]}}"#,
    "Discard a card, then draw a card. When you discard a nonland card this way, ~ deals damage equal to that card's mana value to target creature or planeswalker.",
    &[
        ("a nonland card this way", "a land card this way"),
        ("a nonland card this way", "a card this way"),
        ("When you discard", "If you discard"),
        ("When you discard", "When a player discards"),
        ("this way", "this turn"),
        ("nonland card this way", "nonland cards this way"),
    ],
    &[
        (r#""op":"Ge","right":1"#, r#""op":"Ge","right":2"#),
        (r#""selector":[{"Not":{"Type":"Land"}}]"#, r#""selector":[{"Type":"Land"}]"#),
        (r#""op":"Ge","right":1"#, r#""op":"Le","right":1"#),
        (r#"{"Bound":"when2"}"#, r#"{"Target":0}"#),
    ],
)]
#[case::under_your_control_of_your_own_card(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}]}}"#,
    "Whenever ~ deals combat damage to a player, exile up to one target creature you own, then return it to the battlefield under your control.",
    &[
        ("creature you own", "creature you control"),
        ("creature you own", "creature"),
        ("your control", "its owner's hand"),
        ("to the battlefield", "to your hand"),
    ],
    &[
        (r#"{"OwnedBy":"You"}"#, r#"{"ControlledBy":"You"}"#),
        (r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#),
        (r#""to":{"Battlefield":{}}"#, r#""to":{"Battlefield":{"under":"Opponents"}}"#),
        (r#""to":{"Battlefield":{}}"#, r#""to":{"Battlefield":{"tapped":true}}"#),
    ],
)]
fn a_clause_is_said_by_its_own_data_only(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] parts: Swaps<'_>,
) {
    assert!(clx_says(&ability(data), clause), "refused: {clause}");
    let (short, _) = clause
        .trim_end_matches(['.', '"'])
        .rsplit_once(' ')
        .unwrap_or_default();
    assert!(!clx_says(&ability(data), short), "one word less: {short}");
    let longer = format!("{clause} Draw a card.");
    assert!(
        !clx_says(&ability(data), &longer),
        "one step more: {longer}"
    );
    for (from, to) in words {
        assert!(clause.contains(from), "no such words: {from}");
        let near = clause.replacen(from, to, 1);
        assert!(!clx_says(&ability(data), &near), "accepted: {near}");
    }
    for (from, to) in parts {
        assert!(data.contains(from), "no such part: {from}");
        let near = data.replacen(from, to, 1);
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}

#[rstest]
#[case::another_step(
    r#"{"Draw":{}},{"GainLife":{"amount":3}}"#,
    "",
    "draw a card",
    "you gain 3 life"
)]
#[case::the_same_target(
    r#"{"Tap":{"what":{"Target":0}}},{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Haste"}],"duration":"Forever"}}"#,
    r#"{"what":{"Object":[{"Type":"Creature"}]}}"#,
    "tap target creature",
    "it gains haste"
)]
fn a_free_sentence_is_outside_the_option(
    #[case] steps: &str,
    #[case] targets: &str,
    #[case] first: &str,
    #[case] next: &str,
) {
    let spell = format!(
        r#"{{"Spell":{{"targets":[{targets}],"effects":[{{"May":{{"effects":[{steps}]}}}}]}}}}"#
    );
    let held = format!("You may {first}. If you do, {next}.");
    assert!(clx_says(&ability(&spell), &held), "refused: {held}");
    for free in [
        format!("You may {first}. {next}."),
        format!("You may {first}. Then {next}."),
    ] {
        assert!(!clx_says(&ability(&spell), &free), "accepted: {free}");
    }
}

#[rstest]
#[case::the_card_before("~ deals damage equal to its power to target creature.", "This")]
#[case::the_card_by_its_name("~ deals damage to target creature equal to ~'s power.", "This")]
#[case::the_target_before(
    "~ deals damage to target creature equal to that creature's power.",
    "Target"
)]
fn a_pronoun_waits_for_its_object(#[case] clause: &str, #[case] of: &str) {
    for data in ["This", "Target"] {
        let of_what = if data == "This" {
            r#""This""#
        } else {
            r#"{"Target":0}"#
        };
        let spell = format!(
            r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":[{{"DealDamage":{{"to":{{"Target":0}},"amount":{{"Stat":{{"of":{of_what},"stat":"Power"}}}}}}}}]}}}}"#
        );
        assert_eq!(
            clx_says(&ability(&spell), clause),
            data == of,
            "{data}: {clause}"
        );
    }
}

#[rstest]
#[case::a_count(
    r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}"#,
    " while you control a creature,",
    ", if you control a creature,"
)]
#[case::your_turn(r#""YourTurn""#, " during your turn,", ", if it's your turn,")]
#[case::your_main_phase(
    r#"{"All":[{"CountOf":{"subject":"This","selector":[{"WasCast":{"by":"You"}}],"op":"Ge","right":1}},{"Any":[{"Step":"Main1"},{"Step":"Main2"}]},"YourTurn"]}"#,
    " during your main phase,",
    ", if it's your main phase,"
)]
fn a_while_is_no_intervening_if(#[case] asked: &str, #[case] once: &str, #[case] both: &str) {
    let trigger = |asked: &str| {
        ability(&format!(
            r#"{{"Triggered":{{"when":{{"SpellCast":{{"what":[{{"Type":"Instant"}}],"by":"You"}}}},"if":{asked},"effects":[{{"Draw":{{"count":1}}}}]}}}}"#
        ))
    };
    let said = |words: &str| format!("Whenever you cast an instant spell{words} draw a card.");
    let at_trigger = trigger(&format!(r#"{{"AtTrigger":{asked}}}"#));
    assert!(clx_says(&at_trigger, &said(once)), "refused: {once}");
    assert!(!clx_says(&at_trigger, &said(both)), "accepted: {both}");
    assert!(!clx_says(&trigger(asked), &said(once)), "accepted: {once}");
}
