# Bench: the flows of asks.mjs on both commits

- A: `2e711294f69b816c17cd96b5012b0e1de2f36c5e` (2e711294, 2026-12-30)
- B: `HEAD` (21d98248, 2026-12-30)
- 18 flows at 1400x900, 1280x720, 390x844, 1 plays each; **partial run**

**B is mixed against A.**

| Measure (weighted over all flows) | B minus A, 95 % interval | Verdict |
| --- | --- | --- |
| Clicks * | 0 (0 to 0) | no difference |
| Questions one after another * | 0 (0 to 0) | no difference |
| Windows opened * | 0 (0 to 0) | no difference |
| Expert time * | +0.24 (0 to +0.53) | no difference |
| New words to read | +1.93 (-2.18 to +7.72) | unclear |
| Boxes that moved | -0.28 (-0.76 to +0.07) | no difference |
| Boxes moving by themselves | 0 (0 to 0) | no difference |
| Layout shift | 0 (-0.01 to +0) | no difference |
| Frames over 50 ms | -0.86 (-1.68 to +0.04) | unclear |
| Click to first change | +2.83 (-11.41 to +19.74) | no difference |
| Accessibility faults (axe) | 0 (0 to 0) | no difference |
| Contrast faults (axe) | 0 (0 to 0) | no difference |
| Smallest side pressed | 0 (0 to 0) | no difference |
| Controls under 44 px (touch) | 0 (0 to 0) | no difference |

\* main measure

## Flows that got worse (1)

| Flow | Weight | Worse in |
| --- | --- | --- |
| equal-triggers | 2 | New words to read +31 |

## Worst flows of A

The words of equal-triggers are what its two triggers do.
