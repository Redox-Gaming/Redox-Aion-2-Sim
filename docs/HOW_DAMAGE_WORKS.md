# How the damage works

How the simulator turns your stats into damage, for players who want to know where a number comes from or check it. It covers hits on monsters under EU/NA rules. The code is `src/damage.rs`; the numbers are in `data/game.toml` and `data/<class>/skills.toml`.

NCSoft does not publish its formulas. How sure each part is stands [at the end](#how-sure-is-this).

## The short version

A hit is worked out in five steps:

1. **Attack:** your Attack, after everything that raises it.
2. **The skill:** a percentage of that Attack, plus a fixed number that grows with the skill's level.
3. **Defense:** comes off here, before anything multiplies.
4. **Boosts:** a few separate piles. Inside a pile everything adds; the piles multiply each other.
5. **Luck:** crit, Double, Perfect and Multi-Hit.

So a boost is worth less the more you already have in the same pile. With 100% damage boost, 10 more points are 5% more damage, not 10%.

## The formula

    attack = (gear attack × weapon boost × power shard + other attack) × (1 + Attack increase)
             + PvE Attack + Boss Attack + Front or Back Attack

    hit    = (attack × skill % + skill number − defense) × skill's PvE multiplier
             × (1 + all damage boosts − damage tolerance)
             × (1 + Element Boost)
             × (1 + Front or Back Damage Boost)
             × effects on the target
             × luck

### 1. Attack

| Part | What it is |
|---|---|
| Gear attack | Every Attack line on your items, manastones included |
| Weapon boost | 1 + Weapon Damage Boost. Raises gear attack only |
| Power shard | 1 + 5% or 10%, plus 1 point for every 100 Power Shard Damage Boost. Raises gear attack only, and only for hits by you or your summons |
| Other attack | The rest of the Attack on your stat screen, before Attack increase |
| Attack increase | Destruction, Might and gear added together, plus buffs that raise Attack |
| PvE, Boss, Front and Back Attack | Added last, so Attack increase does not raise them |

A buff of "+10% Attack" joins the Attack increase you already have. At 35% it takes 1.35 to 1.45, which is 7.4% more, not 10%.

### 2. The skill

Every skill does a percentage of your Attack plus a number for its level. Some also have a PvE multiplier from the patch notes. All three are in `skills.toml`.

### 3. Defense

(Defense − your Penetration) / 10 comes off, never less than 0. It comes off **once per cast**, shared between the hits of that cast. Triggered damage, such as a passive, loses the full amount every time.

Because it comes off before the boosts, small hits suffer much more from it than big ones.

The training dummy has about 1,400 Defense, and also takes a fixed 275 off your Attack. Both numbers were worked out from real hits.

### 4. Boosts

| Pile | What adds up in it |
|---|---|
| Damage boost | Damage Boost, PvE Damage Boost, Boss Damage Boost, the boost against a species, the Battle Enhance Scroll, and many buffs. The target's damage tolerance is subtracted here |
| Element Boost | The boosts for the skill's own element, and those for all elements |
| Side | Front or Back Damage Boost |
| Effects on the target | "Takes more damage" effects. Each one multiplies on its own |

One buff can be in two piles. A Sorcerer's Element Enhancement adds to both damage boost and Element Boost.

### 5. Luck

Each roll is made separately, and they multiply.

| Roll | Chance | Damage |
|---|---|---|
| Crit | (Critical Hit − crit resist) / 10, in %. **At most 50%** | × (1.5 + Critical Damage Boost). Summons: 1.2 instead of 1.5 |
| Double | Double − resist | × 2 |
| Perfect | Perfect − resist | Your highest possible roll × 1.05. Usually 6 to 7% above an average hit; without `min_attack` and `max_attack` in the character file, 5.7% |
| Multi-Hit | Multi-Hit − resist, **+ 20 points** the stat screen does not show | × 1.05 for each extra hit, up to 4. After the first, each further one has a 75% chance |

- 500 Critical Hit reaches the cap on a target without crit resist, such as the dummy. More than that only helps against a target that has some.
- A specialisation with "+50% Multi-Hit Chance" adds 50 points.
- A target can parry if your Accuracy is too low for it: 10% of hits for every 100 missing, never from behind. A parried hit does 44%.

Normally the simulator uses the average of all this, so a ranking does not depend on luck. `--luck` rolls it for real.

## What can do what

| Damage | Crit | Double, Perfect | Multi-Hit | Power shard |
|---|---|---|---|---|
| Your own hits | yes | yes | yes | yes |
| Summons | yes, weaker | yes | yes | yes |
| Triggered damage, passives | yes | yes | never | no |
| Burns and other damage over time | never | never | never | no |

Only your own hits and those of your summons set off passives. The chance is rolled for every hit, not every cast.

## When buffs count

| Damage | Uses the buffs you have |
|---|---|
| Summons, and some skills that fly to the target (Flame Arrow, Burst, Pyroclasm, Firestorm) | 0.2 s after the cast. Later buffs change nothing |
| All other hits, delayed and triggered damage included | When it lands |
| Burns | When the hit or summon that starts them does. All ticks then stay the same |

Effects on the target always count when the hit lands. Delayed Explosion's does nothing for burns. A new burn of the same kind replaces the old one; they do not stack.

## Cooldowns

- Cooldown reduction takes its percentage off the tooltip, and the result is rounded **down** to 0.05 s.
- "Reduces cooldown by 10 seconds" takes off the full 10 seconds, whatever your cooldown reduction. A few skills say they are not affected.
- The internal cooldown of a passive ignores your cooldown reduction.

## An example

One Flame Arrow at level 20 from `characters/example_sorcerer.toml`, a made-up character, on the training dummy, with the Battle Enhance Scroll and a 10% Power Shard:

| Step | Calculation | Result |
|---|---|---|
| Other attack | 5,000 / 1.35 − 3,000 | 703.7 |
| Attack | (3,000 × 1.30 × 1.11 + 703.7) × 1.35 + 300 + 30 | 7,124 |
| The dummy | − 275 | 6,849 |
| The skill | (6,849 × 63% + 848) × 1.05 | 5,421 |
| Damage boost | × (1 + 0.40 + 0.60 + 0.10) | **11,384** |
| A crit | × (1.5 + 0.15) | 18,784 |
| Average with all luck | × 1.896 | 21,579 |

To check it, put `0 flame_arrow` in a text file and play it back:

    aion2-sim replay one.txt -t 5 --details

Flame Arrow's line shows 21,579 and 11,384: with average luck and before luck. The lines under it are the passives it sets off.

## How sure is this?

| Part | How we know |
|---|---|
| The boost piles, Double, Multi-Hit size, the 50% crit cap | Measured in game. Most of it on one Sorcerer |
| Skill percentages and numbers | Game data from shugo.gg, checked against tooltips |
| When buffs count, what can crit or Multi-Hit | Measured on a Sorcerer. Other classes are assumed to follow the same rules |
| The hidden 20 points of Multi-Hit | Measured on several characters. Where they come from is unknown |
| Perfect | The rule fits two Sorcerers and a Cleric. It is our reading, not something the game says |
| Defense / 10 | Player tests. Measured hits on one boss fit it coming off once per cast and before the boosts |
| The dummy's 275 and 1,400 | The 275 was fitted on two characters with very different Attack. The 1,400 is less sure: 1,240 to 1,540 |
| Parry | Player tests for the chance. The 44% comes from only three hits |

**Not in the simulator:** Critical Attack, whose place in the formula is not known, and Stagger, during which every hit is a crit. Most bosses' defense and resists are not known either. Set your own under `[target]` in the character file.

Found something that does not match the game? The most useful evidence is one skill, on the training dummy, with no buffs, and your stat screen.
