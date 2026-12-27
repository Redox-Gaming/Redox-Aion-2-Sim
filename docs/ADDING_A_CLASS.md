# Adding a class, and changing numbers

A class is three files in `data/<class>/`. No programming is needed: the Cleric and the Chanter are only files. (The Sorcerer still has a little code from before that was possible. Do not copy it.)

| File | Holds |
|---|---|
| `class.toml` | What there is and what it does: skills, damage sources, buffs, what hits set off |
| `skills.toml` | The numbers: damage per level, cooldowns, costs. **This is what a patch changes** |
| `timing.toml` | Pauses between casts, and how long after a cast it hits |

`data/game.toml` holds the rules that are the same for every class, `data/targets.toml` the enemies, `data/party.toml` how much each class does in a party.

## Trying your files

`data/` is built into the program, so an edit there does nothing by itself. Read the folder instead:

    aion2-sim run --data data -c characters/me.toml -r rotations/cleric/main.txt

A folder of your own works too. It is laid out like `data/` and only needs the files that differ; for the rest the program uses its own and says so.

## Start from the template

[`class-template/`](class-template) is a small, complete class that runs:

    aion2-sim run --data docs/class-template -c docs/class-template/character.toml -r docs/class-template/rotation.txt

1. Copy the folder, rename `warden` inside it to your class, and change `name` and `label` in `class.toml`.
2. Replace one skill at a time and run it after each one. A mistake is named with its place in the file.
3. Look at `data/cleric/` and `data/chanter/` for real examples of harder things.

**The program insists on:**

- all five specialisations of every skill that is not a stigma, even if one does nothing: `{ spec = 2, no_damage = "absorbs HP" }`
- 40 numbers in every `levels` of a skill or passive, 25 for a stigma. Leave `levels` out for a skill without damage
- a `[skills.<name>]` for every skill, and a `[gap.<name>]` with a `default` for every button
- every number in `[buffs]`, `[passives]` and `[per_level]` used somewhere

## Words in class.toml

**A number** can always be the name of one in `skills.toml`. **A condition** `spec = 4`, `without_spec = 4` or `level = 10` means "only with that specialisation", "only without it" or "only from that level on". Below a skill it is about that skill; elsewhere, or for a level, say whose with `of = "<skill or passive>"`.

### `[[chains]]`: skills that follow each other on one button

`name`, `steps`, `window` (seconds in which the next step stays open), `main = true` for the one that fills every gap.

### `[[skills]]`

| Word | Meaning |
|---|---|
| `name`, `label` | In files, and as the game shows it |
| `stigma = true` | It is a stigma |
| `steps` | What a cast does, see below. Or `nothing = "heals"` with the reason why it does nothing here |
| `unlocks` | What specialisations and levels change, see below |
| `level_of` | It has the level and specialisations of that skill |
| `button` | It is another version of that skill, and also shares its cooldown |
| `needs = { skill = "...", spec = 4 }` | You only have it with that specialisation |
| `during`, `stacks` | Castable only while that buff is up, with at least so many stacks |
| `opened = true` | Castable only for a moment after something opened it |
| `uses` | Casts it can store. One comes back per cooldown |
| `fixed_gap` | Combat Speed does not shorten the pause after it |
| `fixed_cooldown` | Other skills do not shorten its cooldown |

**Steps.** Each does one thing:

| Word | What happens |
|---|---|
| `land` | That source hits. `share` for a part of its damage |
| `launch` | Something that flies or attacks by itself: it reads your buffs 0.2 s after the cast. The source has a `volley` |
| `burn` | That source starts its damage over time |
| `give` | That buff starts. `lasts` in seconds, or `until` a delay, or neither if the skill has a `duration`. `add` for several stacks |
| `end`, `spend` | The buff ends, or loses `by` stacks |
| `sooner` | That skill's cooldown gets `by` seconds shorter. `all` is every skill |
| `reset` | That skill is ready at once |
| `open` | That `opened` skill can be cast for `lasts` seconds, `uses` times |
| `gain_mp` | You get MP |

`land`, `burn` and `give` need `after`, a delay from `timing.toml`. `up` or `down` make a step depend on a buff at the cast: it has at least, or less than, `left` seconds left. With `up` also `stacks` (at least) and `most` (at most).

**Unlocks.** One line for each `spec` or `level`. It either changes something or says why not:

| Word | Meaning |
|---|---|
| `hit_times`, `hit_percent` | Damage times this, or this many % more |
| `cooldown_add`, `mp_add`, `mp_times` | Changes cooldown or cost |
| `uses_add` | More stored casts |
| `faster` | Skill speed: shortens the pause after it and the `delays` it names. 1.2 is +20% |
| `hits_faster` | Shortens only the `delays` |
| `charge_faster` | Charges faster |
| `add = { name = 5 }` | Adds to numbers in `skills.toml` |
| `skills = [...]` | Whose numbers change, if not only its own |
| `unchecked = "..."` | It works, but was never measured in game. The player is told |
| `no_damage = "..."` | It does nothing for damage. With `note = true` the player is told |
| `not_built = "..."` | It would change damage, but nobody knows how. A character that has it is refused |

A specialisation that is a condition somewhere else in the file needs no line here.

### `[[sources]]`: everything that does damage

| Word | Meaning |
|---|---|
| `name`, `label` | The label is what results show |
| `element` | `physical`, `fire`, `water`, `earth` or `wind` |
| `kind` | `own`: your hit. `summon`: a hit of something you summoned. `triggered`: set off by another hit, or late. `burn`: damage over time. This decides what can crit or Multi-Hit, see [How the damage works](HOW_DAMAGE_WORKS.md) |
| `skill`, `times` | It does the damage of one hit of that skill, times this |
| `passive` | It has a tooltip of its own under `[procs]` |
| `share_of`, `share_hits` | It does a part of that skill's whole damage; the part is `share` under `[procs]`. `share_hits` is how many of the skill's hits make the whole |
| `burns_as` | Its damage over time is listed under that source |
| `volley` | Several hits: `first` and `every` are delays, `hits` how many, or `lasts` until when. `grows_from` and `grows` make later hits stronger. `burn` and `burn_after` start a burn |
| `always_crit`, `always_multi_hit`, `never_parried` | Such as `{ spec = 4, of = "bolt" }` |
| `multi_hit` | More Multi-Hit chance: `{ points = 50, spec = 3, of = "slash" }` |

### `[[buffs]]`: buffs on you, debuffs on the target

`name`, `label`, `from` (the skill that gives it), `stacks` (how many there can be), `show = true` to print its uptime.

### `[[procs]]`: what hits set off

Only `own` and `summon` hits set something off.

| Word | Meaning |
|---|---|
| `from`, `except`, `element` | Which hits |
| `during`, `stacks` | Only while one of these buffs is up |
| `on_crit = true`, `side` | Only crits; only from the `front` or `back` |
| `target_hp_above`, `target_hp_below` | In % |
| `every`, `chance` | At most once in so many seconds; from 0 to 1 |
| `then` | Steps that happen at once, without `after` |

### `[[mods]]`: what changes your numbers during a fight

What always holds is on the stat screen already, so it must **not** be here.

| Word | Meaning |
|---|---|
| `during`, `without` | Only while that buff is up, or is not |
| `per_stack = true` | Once for each stack |
| `mp_below`, `target_hp_below`, `side` | Other conditions |
| `only`, `except`, `element` | Which sources |
| `for` | Who gets it: left out for you, `"party"` for the others, `"all"` for both. Whatever lowers something of the target is `"all"` |
| `on_screen = true` | A buff that is always on and therefore on the stat screen. Needs `level` |
| `times` | Multiplies all of its numbers |

What it changes, added to what you have: `attack` (Attack increase, %), `boost` (the damage boosts), `element_boost`, `side_boost`, `weapon` (Weapon Damage Boost), `critical_hit`, `crit_damage`, `double`, `perfect`, `multi_hit`, `accuracy`, `speed`, `cooldown_reduction`, `max_mp`, `defense` (% of the target's). `taken` and `hit_times` multiply. [How the damage works](HOW_DAMAGE_WORKS.md) says which of these add up with which.

## Numbers in skills.toml

| Where | Words |
|---|---|
| `[skills.x]` | `ratio` (% of Attack), `levels` (the fixed number at each level), `hits` (into how many hits the tooltip's damage is split), `times`, `pve` (PvE multiplier from patch notes), `cooldown`, `mp` (below 0 gives MP), `charge` (seconds), `duration` (of its buff, for each level). `cooldown_10` and the like are added from that level of a stigma on |
| `[procs.x]` | For passives and parts of skills: `ratio` and `levels`, or `share` and `tick` of the skill; `interval`, `chance`, `duration`, `tick_every`, `min_target_hp` |
| `[buffs]`, `[passives]` | Any number you want to use by name in `class.toml` |
| `[per_level]` | One that grows with a level: `{ of = "thorns", first = 5.0, more = 0.5 }` |

**The tooltip's two parts.** A tooltip shows `ratio × Attack + number`, already added up. Two tooltips of the same level at different Attack give both.

## What nobody can say yet

These have no words so far: resources other than MP, blocking, Stagger and the skills that need it, several targets, skills after a dodge or in flight, and rules with "or" in them. If your class needs one, open an issue that says what it does in the game before you work around it.

## What to measure

A tooltip has the damage. Times have to be measured on the training dummy, for example from a recording: how long after a cast it hits, and how soon the next skill can follow. Do that without buffs, and write down the Combat Speed.

Mark every number that is not from a tooltip: `MEASURED` with how often, `INFERRED` for your reading of the evidence, `guess` for the rest. A guess is fine. A guess that looks like a fact is not.

## Before you send it in

- [ ] `data/<class>/` with all three files. The top of each says where its numbers come from, for which patch, and what was left out
- [ ] Every damaging skill, passive and stigma is there or named as left out
- [ ] `characters/example_<class>.toml`, made up, with round numbers
- [ ] `rotations/<class>/main.txt`
- [ ] A line `from_files!("<class>")` in `src/classes/mod.rs`, which builds it in
- [ ] A test in `src/tests/<class>.rs`: a few hits worked out by hand, and that every skill can be cast and hits
- [ ] The class in the README's table, with what is still an estimate, and in `AGENTS.md`
- [ ] `cargo test` passes. Two tests list all classes by name and need the new one: in `tests/cli.rs` and `src/tests/classes.rs`
