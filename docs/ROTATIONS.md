# Writing a rotation

A rotation is a text file with a list of skills, most important first. Before every cast the simulator reads the list from the top and uses the first line that is ready and allowed. A skill on cooldown is skipped.

    name: My Cleric
    class: cleric
    optional:            # skills the rotation can do without
    power_burst
    opener:              # cast once, in this order
    prayer_of_amplification
    chain_of_torment
    priority:            # checked from the top before every cast
    chain_of_torment
    divine_aura
    bolt by hand if not condemnation.ready
    judgment_thunder if not judgment_thunder.last
    retribution_chain    # always possible, so it fills every gap

`#` starts a comment. Your own rotations can go straight into `rotations/`: Git ignores files there that are not in a class folder.

**Names:** `aion2-sim list --class cleric` prints every skill, chain and buff of a class. A wrong name is refused with the list of right ones, and all bad lines of a file are reported at once.

**Chains:** the name of a chain, or of its first skill, casts whichever step is due.

## Sections

| Section | What it does |
|---|---|
| `class:` | The class. Always give it |
| `requires:` | What a build must have besides the skills that are cast, one a line: `bolt level 16 spec 5`, `power_burst level 10`. Stigmas have no `spec` |
| `optional:` | Skills whose lines are skipped if the build does not have them |
| `opener:` | Cast once, in order. Each is waited for, at most 10 s. One that waiting cannot help is skipped with a warning |
| `priority:` | The list. Lines before any header belong here too |

Every skill a rotation casts is needed, unless it is optional. A build that lacks something is refused, with everything that is missing.

## Conditions

`skill if <condition>` casts only while the condition holds. `wait if <condition>` casts nothing at all while it holds.

| Word | Meaning |
|---|---|
| `time`, `remaining` | Seconds since the start, seconds left |
| `mp`, `mp_pct` | MP, and MP in % |
| `target_hp` | HP of the target in % |
| `chain`, `chain.remains` | The step of the main chain that is due (1, 2, ...), and the seconds until it starts over |
| `X.up`, `X.remains`, `X.stacks` | Buff X is up, its seconds left, its stacks |
| `S.ready`, `S.cooldown` | Skill S can be cast, seconds until it is back |
| `S.last`, `S.casts` | S was the cast before this one, how often it was cast |
| `S.uses` | How many casts of S are stored |

Join them with `and`, `or`, `not`, `< <= > >= == !=`, `+ - * /` and brackets.

`X.up`, `S.ready` and `S.last` are yes or no; everything else is a number. So write `bolt.ready`, not `bolt.ready == 1`, and `bolt.cooldown < 3`, not `bolt.cooldown`. Comparisons cannot be chained: `1 < time < 5` is `time > 1 and time < 5`.

## Pressed by hand

`skill by hand` or `skill by hand if <condition>` marks a line that a person presses. Lines without the mark are held down or in the game's own Macro. The mark does nothing until you give `run` or `timeline` a delay:

    aion2-sim run -r rotations/sorcerer/main.txt -t 200 --vary 70 --late 0.3

- A marked line is then cast only after its skill has been ready and its condition true for about 0.3 s: from half to one and a half times that, different for every press.
- Meanwhile the lines without a mark go on, as the held buttons do. A line whose condition ends before the press is missed.
- The time also runs while another skill is being cast or charged, because you see the next one light up.
- The opener is never late: you know it by heart. `wait` cannot be marked.
- It leaves out wrong buttons, forgotten skills, dodging, and presses planned ahead because you watch a cooldown run down.

Compare rotations only if all of them are marked: one without marks keeps its perfect hands, and a note says so.

## What to watch out for

- **A line that is always ready blocks everything below it.** The main chain belongs at the bottom. After a run, the note "never cast" names lines that did nothing.
- **A ready skill higher up is waited for,** even if a lower one could be cast a moment sooner.
- **Without `--late` the simulator has perfect hands.** It presses at the right hundredth of a second. A rotation with many conditions can lose its lead when a person plays it, so look at it with `--late 0.3` too.
- **The game's own Macro** tries its skills in a fixed order, like this list does. The rotations that come with the program say in their comments which part is made for it.
- **One fight length can mislead.** Compare with `-t 200 --vary 70`.

`--from-hit` starts the clock at the first damage, at most 3 s after you could first cast. What you do before that counts as preparation.
`--end-hp 0` lets the target die over the fight, for skills that depend on its HP. `--dummy` follows the real training dummy, whose small HP cuts burns short.

## Searching for a better one

`tools/search.py`, in the source only, changes a rotation a little, again and again, and keeps what does more damage. It works for the **Sorcerer only** so far, and needs Python 3.11 and a built program:

    python tools/search.py rules rotations/sorcerer/main.txt -c characters/me.toml -t 200 --vary 70 --speeds 5 --secs 120 -o rotations/new.txt

It searches with perfect hands and does not mark the lines it adds. Mark those yourself, then compare the result with `--late 0.3`.
