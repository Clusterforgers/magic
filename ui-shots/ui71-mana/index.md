# How much mana, and why

Before is `origin/stage-v231`, after is this branch, on real tables of the bench (`web/bench/flows/mana.mjs`). `report.md` has the measures, `readers.md` the readers.

## What misled, and what each place says now

| Place | Before | After |
| --- | --- | --- |
| Your number, four lands with Overflowing Mana | "U1 G3": it counted sources, the table makes 8 | "8 mana U2 G6" |
| Your number, a Forest with Wild Growth, a Forest and an Island | "U1 G2" for 4 mana | "4 mana U1 G3" |
| Your number, Gaea's Cradle with four creatures and three lands | counted the Cradle as one | "7 mana U1 G6" |
| Your number, Mirari's Wake with a bounce land, a filter land, Command Tower and Sol Ring | "W2 U2 G3 C2" for 12 mana | "12 mana W U G C", the kinds counted only where they add up; Command Tower without a commander counts for nothing |
| Your number on a phone | none while the row was full | the number first in its row, the last to give way |
| Where it comes from | nowhere | a press or the mouse on the number: "4 lands 4, Overflowing Mana +4" |
| A land on the table | every source of yours wore its symbol, one "G" for a land that makes GG | a land that makes one wears nothing; any seat's land that makes more wears "G 2", in a pile and under another card too |
| Reading a land | "Taps for G G" with no reason, below the fold at 1280x720 | "Makes G G: one of its own, one by Overflowing Mana", in view |
| A filter land (Mystic Gate) | "C / WW / WU / UU", cut off | the one mana it adds is no mark; doubled it wears 2 |
| A laid-out payment, on the card | "pays W" for a land that adds WU | "pays WU" |
| A payment that taps more than it asks | silent | "1 mana stays in your pool", in the panel, the dock and the phone's sheet |
| A spell that costs more than it prints | 3 circles for a card of 2 | "Thalia, Guardian of Thraben: costs 1 more." |
| Two kickers that cannot both be paid (us40) | "Cast with 2 extras", then refused and taken back | "You cannot pay for both: … in all. Take one back.", and the button waits |
| A refused cast's "you have N mana" (`why.rs`) | counted sources | the mana they make |
| The rule of a boss fight | three chips by name alone; on a phone hidden behind "+1" | its name with its sentence leads the row, on a phone on two lines |

## Pictures

Each name has a `-before` and an `-after`, with the width in the name.

- `boss-number-*`: four lands under Overflowing Mana.
- `boss-number-and-arena-rule-390`: the same table on a phone, with the fight's rule.
- `where-the-mana-comes-from-*`: the mouse or a finger on the number.
- `reading-a-doubled-land-*`: a Forest in the large view.
- `enchanted-land-*`: a Forest with Wild Growth.
- `changing-land-*`: Gaea's Cradle beside four creatures.
- `four-seats-*`: Mirari's Wake at a table of four.
- `payment-leaves-mana-*`: Doom Blade paid with a bounce land.
- `payment-costs-more-*`: Doom Blade under Thalia.
- `two-kickers-not-payable-*`: both kickers of Stormscape Battlemage chosen with six lands.
