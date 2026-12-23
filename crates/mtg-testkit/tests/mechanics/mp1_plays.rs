//! Goal: casting, costs and zones played as tables with real cards: a limit on the spell cast looks at the face cast, an Omen is shuffled away, the return, sacrifice or exile of dash, blitz and warp comes at the next end step whatever happens to enters triggers and never touches another object, a cost equal to a missing mana cost can't be paid, keywords given to a spell (casualty, conspire, replicate) are offered and paid for apart from kicker and bargain, and cycling a card counts once as cycling or discarding.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rstest::rstest;

use crate::mp1_script::play;

/// CR 601.3, 712.8a, 709.4, 715.3: "cast a spell with mana value N or less" is about the spell, so about the face it is
/// cast as.
#[rstest]
#[case::the_back_face_of_valki_is_seven_and_an_adventure_is_two(
    "bf 0 Mountain*3
     bf 1 Serra Angel
     hand 0 Kari Zev's Expertise; Valki, God of Lies // Tibalt, Cosmic Impostor; Bonecrusher Giant // Stomp
     do
     cast Kari Zev's Expertise
     tgt Serra Angel
     settle
     cards Bonecrusher Giant
     tgt P1
     life 1 18
     in exile 0 Bonecrusher Giant
     in hand 0 Valki, God of Lies"
)]
#[case::valki_is_cast_as_valki(
    "bf 0 Mountain*3
     bf 1 Serra Angel
     hand 0 Kari Zev's Expertise; Valki, God of Lies // Tibalt, Cosmic Impostor
     do
     cast Kari Zev's Expertise
     tgt Serra Angel
     settle
     y
     on 0 Valki, God of Lies 2/1
     off Tibalt, Cosmic Impostor"
)]
#[case::a_half_of_a_split_card_is_judged_and_not_both(
    "bf 0 Island*5
     hand 0 Baral's Expertise; Fire // Ice
     do
     cast Baral's Expertise
     settle
     y
     opt Fire
     tgt P1
     life 1 18
     in gy 0 Fire // Ice"
)]
#[case::a_total_is_the_total_of_the_spells(
    "bf 0 Primeval Spawn; Swamp*3
     hand 0 Murder
     lib 0 Serra Angel*2; Valki, God of Lies // Tibalt, Cosmic Impostor; Forest*7
     do
     cast Murder
     tgt Primeval Spawn
     settle
     cards Valki, God of Lies
     opt Tibalt
     on 0 Tibalt, Cosmic Impostor
     in exile 0 Serra Angel"
)]
fn a_limit_on_the_spell_judges_the_face_cast(#[case] script: &str) {
    play(script);
}

/// CR 720.3d: an Omen is shuffled into its owner's library as it resolves, and is put into the graveyard when it does not.
#[rstest]
#[case::resolved(
    "bf 0 Swamp*2; Serra Angel
     hand 0 Feral Deathgorger // Dusk Sight
     lib 0 Forest*2
     do
     cast Feral Deathgorger
     tgt Serra Angel
     settle
     on 0 Serra Angel 5/5
     in lib 0 Feral Deathgorger"
)]
#[case::countered(
    "bf 0 Swamp*2; Serra Angel
     bf 1 Island*2
     hand 0 Feral Deathgorger // Dusk Sight
     hand 1 Counterspell
     do
     cast Feral Deathgorger
     tgt Serra Angel
     to 1
     cast Counterspell
     tgt Dusk Sight
     settle
     in gy 0 Feral Deathgorger"
)]
fn an_omen_goes_to_the_library(#[case] script: &str) {
    play(script);
}

/// CR 702.109a, 702.152a, 702.185a: the delayed trigger comes with the resolution of the spell, which no enters trigger
/// does, and is about the permanent that entered.
#[rstest]
#[case::dash_under_torpor_orb(
    "bf 0 Torpor Orb; Mountain*2
     hand 0 Zurgo Bellstriker
     do
     cast Zurgo Bellstriker
     opt Dash
     res
     stack 0
     until End
     settle
     in hand 0 Zurgo Bellstriker"
)]
#[case::dash_under_panharmonicon_sets_up_one(
    "bf 0 Panharmonicon; Mountain*4
     hand 0 Goblin Heelcutter
     do
     cast Goblin Heelcutter
     opt Dash
     settle
     until End
     stack 1
     settle
     in hand 0 Goblin Heelcutter"
)]
#[case::warp_under_torpor_orb(
    "bf 0 Torpor Orb; Mountain*5
     hand 0 Nova Hellkite
     do
     cast Nova Hellkite
     opt Warp
     settle
     on 0 Nova Hellkite 4/5
     until End
     settle
     in exile 0 Nova Hellkite"
)]
#[case::blitz_given_to_the_spell(
    "bf 0 Henzie \"Toolbox\" Torre; Torpor Orb; Plains*9
     hand 0 Serra Angel
     do
     cast Serra Angel
     opt Blitz
     settle
     until End
     stack 1
     settle
     in gy 0 Serra Angel
     in hand 0 Forest"
)]
#[case::a_dashed_creature_that_came_back_stays(
    "bf 0 Mountain*2; Plains*3
     hand 0 Zurgo Bellstriker; Cloudshift
     do
     cast Zurgo Bellstriker
     opt Dash
     settle
     cast Cloudshift
     tgt Zurgo Bellstriker
     settle
     until End
     settle
     on 0 Zurgo Bellstriker"
)]
fn the_next_end_step_takes_what_was_cast_that_way(#[case] script: &str) {
    play(script);
}

/// CR 118.6, 702.34a: "flashback cost equal to its mana cost" is no cost for a card without a mana cost.
#[rstest]
#[case::no_mana_cost(
    "bf 0 Island*8
     gy 0 Ancestral Vision
     hand 0 Snapcaster Mage
     do
     cast Snapcaster Mage
     settle
     tgt Ancestral Vision
     cannot cast Ancestral Vision"
)]
#[case::a_mana_cost(
    "bf 0 Island*2; Mountain
     gy 0 Lightning Bolt
     hand 0 Snapcaster Mage
     do
     cast Snapcaster Mage
     settle
     can cast Lightning Bolt
     cast Lightning Bolt
     tgt P1
     settle
     life 1 17
     in exile 0 Lightning Bolt"
)]
fn a_missing_mana_cost_is_not_paid(#[case] script: &str) {
    play(script);
}

/// CR 702.56b, 702.78, 702.153: a keyword a spell is given offers its cost, and its trigger reads the payment of that cost.
#[rstest]
#[case::casualty(
    "bf 0 Anhelo, the Painter; Mountain; Serra Angel
     hand 0 Lightning Bolt
     do
     cast Lightning Bolt
     costs 0
     tgt P1
     settle
     life 1 14
     in gy 0 Serra Angel"
)]
#[case::casualty_not_paid(
    "bf 0 Anhelo, the Painter; Mountain; Serra Angel
     hand 0 Lightning Bolt
     do
     cast Lightning Bolt
     tgt P1
     settle
     life 1 17
     on 0 Serra Angel"
)]
#[case::conspire(
    "bf 0 Raiding Schemes; Mountain; Goblin Heelcutter*2
     hand 0 Lightning Bolt
     do
     cast Lightning Bolt
     costs 0
     tgt P1
     settle
     life 1 14"
)]
#[case::replicate_beside_a_kicker_not_paid(
    "bf 0 Djinn Illuminatus; Mountain*3
     hand 0 Burst Lightning
     do
     cast Burst Lightning
     num 2
     tgt P1
     settle
     life 1 14"
)]
#[case::the_giver_is_gone_before_the_copy_is_made(
    "bf 0 Anhelo, the Painter; Mountain*2; Serra Angel
     hand 0 Lightning Bolt*2
     do
     cast Lightning Bolt
     costs 0
     tgt P1
     cast Lightning Bolt
     tgt Anhelo, the Painter
     settle
     off Anhelo, the Painter
     life 1 14"
)]
fn a_given_keyword_is_paid_for(#[case] script: &str) {
    play(script);
}

/// CR 702.33d: a spell is kicked by its kicker, and not by replicate.
#[rstest]
#[case::kicked(
    "bf 0 Hallar, the Firefletcher; Mountain*5
     hand 0 Burst Lightning
     do
     cast Burst Lightning
     costs 0
     tgt P1
     settle
     life 1 15"
)]
#[case::replicated(
    "bf 0 Hallar, the Firefletcher; Djinn Illuminatus; Mountain*2
     hand 0 Burst Lightning
     do
     cast Burst Lightning
     num 1
     tgt P1
     settle
     life 1 16
     on 0 Hallar, the Firefletcher 3/3"
)]
fn replicate_is_no_kicker(#[case] script: &str) {
    play(script);
}

/// CR 702.29d: cycling is discarding, so "cycle or discard" triggers once for a cycled card (Howler's Heavy itself gives -3/-0).
#[test]
fn a_cycled_card_is_cycled_or_discarded_once() {
    play(
        "bf 0 Archfiend of Ifnir; Island*3
         bf 1 Serra Angel
         hand 0 Howler's Heavy
         do
         act Howler's Heavy
         settle
         on 1 Serra Angel 0/3",
    );
}

/// CR 702.37c, 702.109a, 702.162a: "you may cast this card" names no zone, so the cost is open wherever the card can be
/// cast: a commander in the command zone with its tax, a card a permission opens on top of a library.
#[rstest]
#[case::a_dashed_commander(
    "commander
     bf 0 Mountain*2
     cmd 0 Zurgo Bellstriker
     do
     cast Zurgo Bellstriker
     opt Dash
     settle
     until End
     settle
     in hand 0 Zurgo Bellstriker"
)]
#[case::from_the_top_of_a_library(
    "bf 0 Future Sight; Mountain*2
     lib 0 Zurgo Bellstriker; Forest*3
     do
     cast Zurgo Bellstriker
     opt Dash
     settle
     until End
     settle
     in hand 0 Zurgo Bellstriker"
)]
fn a_cost_paid_instead_is_open_in_every_zone(#[case] script: &str) {
    play(script);
}

/// CR 614.6: what an effect does with its tokens reaches the tokens a replacement effect adds or makes instead.
#[rstest]
#[case::doubled(
    "bf 0 Kiki-Jiki, Mirror Breaker; Doubling Season; Grizzly Bears
     do
     act Kiki-Jiki, Mirror Breaker
     tgt Grizzly Bears
     settle
     count 0 Grizzly Bears 3
     until End
     settle
     count 0 Grizzly Bears 1"
)]
#[case::an_encore_with_more_tokens_than_opponents(
    "players 3
     bf 0 Doubling Season; Swamp*4
     gy 0 Briarblade Adept
     do
     act Briarblade Adept
     settle
     count 0 Briarblade Adept 4
     until End
     settle
     count 0 Briarblade Adept 0
     life 1 14
     life 2 14"
)]
fn every_token_made_is_that_token(#[case] script: &str) {
    play(script);
}
