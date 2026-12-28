# Redox Aion 2 Sim

An offline damage simulator for Aion 2. Give it your character and a rotation, and it tells you how much damage they do, what does it, and which change is worth more: another rotation, stat, skill level, specialisation or stigma.

**It is made to be used through an AI assistant.** You say what you play and ask questions in plain language. The assistant writes the files, runs the simulator and explains the results. You can also run it [by hand](#using-it-by-hand).

It only calculates. It does not connect to the game, read from it, or press any keys.

## Supported classes

| Class | Status | Rotations in `rotations/` |
|---|---|---|
| Sorcerer | Supported. The most measured in game | `sorcerer/` |
| Cleric | Supported. Some cast times are estimates | `cleric/` |
| Chanter | Supported. More cast times are estimates | `chanter/` |
| Assassin, Brawler, Gladiator, Ranger, Spiritmaster, Templar | Planned, not there yet | |

Supports: the simulator counts your damage and what your buffs add for your group, **not healing or shields**.

Every supported class has a made-up character in `characters/`. They are there to copy and to try the program with, not as builds to follow.

**Want to help add your class?** Message **reeedox** on Discord. A class is a few data files and needs no programming: [Adding a class](docs/ADDING_A_CLASS.md) says how, and measurements from people who play it help just as much.

## Start here

1. Download the Windows zip from [Releases](../../releases) and unpack it. Nothing has to be installed. Windows may warn about an unknown publisher, because the program is not signed.
2. Open that folder in an AI assistant that can read files and run programs on your PC, such as Claude Code or Codex. A chat in a web browser usually cannot.
3. Paste this, with your own class:

```text
This folder holds Redox Aion 2 Sim, an offline damage simulator for the game Aion 2.
Read AGENTS.md first and follow it. I play a Cleric. Help me enter my character:
tell me which screenshots or numbers you need, and do not guess any of them.
Then simulate my character and tell me what I could improve.
```

Have these ready, as screenshots if your assistant reads pictures: your stat screen with no scrolls or food on, your skill levels, stigmas and specialisations. That is enough to start. Check the numbers it copied. Questions about gear also need the tooltips of your items.

Then ask things like:

- "Which of these rotations is better for a three-minute fight, and is the difference real?"
- "What do I gain from two more levels in this skill?"
- "Is Combat Speed or Damage Boost better for me now?"
- "How much do my buffs add for a party?"
- "Change this rotation so that I press fewer buttons. What does it cost?"

### Updates

The program never goes online, so it cannot tell you about a new version. Two ways to hear of one:

- **Your AI assistant looks for you.** `AGENTS.md` tells it to compare your version with the newest release, say what changed, and ask before it downloads anything. Your characters and rotations come along. You can also just ask: "Is there a newer version?"
- **GitHub tells you.** With a GitHub account, click **Watch** at the top of [the project page](https://github.com/Redox-Gaming/Redox-Aion-2-Sim), then **Custom**, and tick **Releases**.

To update by hand, unpack the new zip into a new folder and copy your own character and rotation files over.

## Using it by hand

It is a command-line program, so double-clicking it only flashes a window. Open a terminal in the unpacked folder and run:

    .\aion2-sim.exe run -c characters/example_cleric.toml -r rotations/cleric/main.txt

Repeat `-r` to compare rotations, and `-c` to compare characters:

    .\aion2-sim.exe run -r rotations/sorcerer/main.txt -r rotations/sorcerer/hellfire_on_cooldown.txt -t 200 --vary 70

    Rotation                  Damage       DPS    vs first    margin  spread
    Main rotation            106.11M      530k           -         -    2.1%
    Hellfire on cooldown      96.08M      480k      -9.47%    ±0.10%    2.4%

| Command | What it does |
|---|---|
| `run` | Compares rotations and characters. `--details` adds what did the damage |
| `timeline` | Prints every cast of one fight |
| `list` | The classes. `list --class cleric` gives the name of every skill and buff of one, as JSON |
| `replay` | Plays a file with one `<seconds> <skill>` on each line |

`--help` has every option. Without `-c` the made-up character of that class plays, and the output says so.

## Answers you can trust

- **Simulate many fight lengths.** At one exact length a rotation can win only because a big hit landed in the last second. `-t 200 --vary 70` plays fights of 60 to 340 s.
- **Compare; do not trust the total.** The difference between two builds is more reliable than the DPS itself. Take less than 1% as a tie.
- **It has perfect hands, unless you say otherwise.** `--late 0.3` presses whatever the rotation marks `by hand` about 0.3 s late, while the game's Macro goes on. A rotation or stat that wins by tight timing can lose that way, so try both.
- **Combat Speed and Cooldown Reduction come in jumps.** A little more can do nothing, or let one more big hit fit into a buff. Try a few values around yours.
- **Pick the target.** Normally you hit a training dummy that never dies. `--target ludra` is a boss. Boss Attack, and Critical Hit above the cap, only show their worth against a boss.
- **Say where you stand.** `--position back`, or `58/27` for percent from the front and from behind. `--close` if you stand next to the target.
- **Supports:** `--party default` adds what your buffs do for a Templar and three damage dealers. Without it only your own damage counts. The other way round is not there yet: a damage dealer cannot be given a support's buffs.
- **Read the notes** above the results. They say what was never measured, and what does nothing here.

## What it does not do

- Stagger, movement, several targets, blocking, and class resources other than MP.
- Theostones and item sets, except for what is on your stat screen anyway.
- Healing and shields. Supports are measured by damage only.
- Most bosses: their defense and resists are not public. `data/targets.toml` has what is known.

Three specialisations are not built yet, and a character that has one is refused with a message: Frost Burst 5 and Ice Chain 5 of the Sorcerer, Rushing Smash 2 of the Chanter.

## More

| Page | What for |
|---|---|
| [AGENTS.md](AGENTS.md) | For the AI assistant: what to ask you, which command answers what, and how to read the results |
| [Character files](docs/CHARACTERS.md) | Every section and stat |
| [Writing a rotation](docs/ROTATIONS.md) | The format and its conditions |
| [How the damage works](docs/HOW_DAMAGE_WORKS.md) | The formula, a worked example, and how sure each part is |
| [Adding a class](docs/ADDING_A_CLASS.md) | The data files, and changing numbers after a patch |
| [Contributing](CONTRIBUTING.md) | Building it, tests, and how the source is laid out |

**Building it yourself** needs [Rust](https://rustup.rs): run `cargo build --release`. The program is then `target/release/aion2-sim`, so use that where this page says `.\aion2-sim.exe`.

**Something does not match the game?** Open an issue with one skill, used on the training dummy without buffs, and your stat screen. Cover your character's name if you do not want it public.

## Credits and licence

The code is under the MIT licence, see [LICENSE](LICENSE). That covers our own work, not the game's data or the numbers from the sites below.

- Skill numbers: [Shugo.GG](https://shugo.gg/skills). Many were checked, and some corrected or added, with tooltips and hits in the game.
- How much damage each class does in a party, and some checks on the Cleric: [NotMeter](https://notmeter.com/).

This is an unofficial fan project. It is not connected to or endorsed by NCSOFT or the sites above. AION 2 and its game data belong to NCSOFT.
