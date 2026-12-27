# Character files

Copy the example of your class in `characters/`, rename the copy and fill in your own numbers. Git ignores everything there that is not named `example_...`, so your character stays yours.

**Percentages are written as on the stat screen:** `double = 25`, not 0.25. Everything in `[stats]` is read **without** buffs, scrolls or food. The stat screen already includes your passives, so never add them.

A file that lacks something is refused, and the message names everything that is missing. Nothing is guessed.

| Section | Holds |
|---|---|
| `name`, `class` | Any name, and `sorcerer`, `cleric` or `chanter` |
| `[stats]` | Your stat screen, see below |
| `[levels]` | Every skill and passive of the class, 1 to 40 as the game shows it with bonuses. 0 if you have not learned it |
| `[stigmas]` | Up to 6, each with its level, 1 to 25. `other = 2` stands for two more that do not matter |
| `[specs]` | The specialisations you chose on each skill, 1 to 5. One fits at skill level 8, two at 12, three at 20. 1, 2 and 3 open at level 8, 4 at 12, 5 at 16 |
| `[on_screen]` | Optional, see [Buffs that are always on](#buffs-that-are-always-on) |
| `[consumables]` | Optional, all off if left out |
| `[target]` | Optional, the training dummy if left out |

Some skills share a level, such as the later steps of a chain. The comments in the example say which. The bonuses of a stigma at level 5, 10, 15 and 20 come by themselves.

## Stats

**Needed:**

| Name | What it is |
|---|---|
| `attack` | Attack on the stat screen |
| `gear_attack` | Every Attack line on every item added up: main lines, bonus lines, soul binding and manastones. Not on the stat screen. For a range, such as 473 to 525, take the middle |
| `attack_increase` | Everything that raises Attack by a percentage, added up: Destruction and Might (0.1% a point), and lines on gear. Not on the stat screen |
| `pve_attack` | PvE Attack |
| `front_attack` | Front Attack |
| `critical_hit` | The number, such as 1500. 10 points are 1% |
| `crit_damage_boost`, `double`, `perfect`, `multi_hit` | In % |
| `weapon_damage_boost`, `damage_boost`, `pve_damage_boost` | In %. `damage_boost` is the general one |
| `power_shard_damage_boost` | The number |
| `combat_speed`, `cooldown_reduction`, `mp_cost_reduction` | In % |
| `max_mp`, `mp_regen` | MP, and natural MP regeneration in combat |

**Optional, 0 if left out:**

| Name | What it is |
|---|---|
| `boss_attack`, `boss_damage_boost` | Count only against a boss |
| `back_attack`, `back_damage_boost`, `back_critical_hit` | Count from behind |
| `front_damage_boost`, `front_critical_hit` | Count from the front |
| `fire_boost`, `water_boost`, `earth_boost`, `wind_boost` | Element Boosts, in % |
| `[stats.species.<name>]` | `attack` and `damage_boost` against one kind of enemy |

**Optional, but better given:**

| Name | What it is |
|---|---|
| `penetration` | How much of the target's defense you ignore. Without it all of a boss's defense counts |
| `accuracy` | Accuracy and PvE Accuracy added together. Without it nothing is parried |
| `min_attack`, `max_attack` | The Attack range on your weapon, with the Max Attack lines of Genus Insight added to the higher number. Give both or neither. They make Perfect hits right: only the difference counts. Without them a Perfect does 1.057 times an average hit |

A stat that is not listed here, such as Critical Attack, is refused instead of being ignored.

**When you change gear,** update `attack`, `gear_attack` and `attack_increase` together. Skill damage follows by itself.

## Buffs that are always on

Undefeated Mantra (Chanter) and Light of Protection (Cleric) are on your stat screen while they are on. If you try another level, or leave the stigma out, the simulator must know what your stats already hold:

    [on_screen]
    undefeated_mantra = 20       # its level when you read your stats, 0 if it was off

Without this, the level in `[stigmas]` is taken. If you leave the stigma out, delete its line in `[stigmas]`; 0 is refused.

## Consumables

| Name | Value |
|---|---|
| `combat_speed_scroll` | Points of Combat Speed: 0, 10, or 15 for the Superior Courage Scroll |
| `battle_enhance_scroll` | `true` or `false`: the Battle Enhance Scroll, 10 points of damage boost |
| `power_shard` | 0, 5 or 10 (%), as its tooltip says. 10 is the Superior Power Shard |
| `benediction_scroll` | The Superior Benediction Scroll, 200 more max MP |
| `accuracy_food`, `crit_food` | Any food whose tooltip gives 100 Accuracy or 100 Critical Hit. Only one food at a time |
| `roasted_fogus`, `holiday_blessing` | 25 Attack, or 25 PvE Attack |

## Target

`--target ludra` on the command line uses an enemy from `data/targets.toml`, whatever the file says. To describe one yourself:

    [target]
    boss = true                  # counts your boss stats and everything below
    raw_defense = 10000          # as the game has it. Your Penetration comes off, and a tenth of the rest counts
    crit_resist = 1000           # 100 points take 10% off your crit chance
    double_resist = 5            # points of %, as are multi_hit_resist and perfect_resist
    damage_tolerance = 50        # points off your damage boosts
    crit_damage_tolerance = 5    # points off your crit damage
    parry = 1200                 # the Accuracy from which on nothing is parried
    species = "undead"           # your stats against that species count

All of these are optional. `defense` can replace `raw_defense` if you only know how much a cast loses. Without either, the dummy's defense is used.
