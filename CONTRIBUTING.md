# Contributing

The goal is a simulator for every class of Aion 2. The most useful help:

- **A number that does not match the game.** Say which skill at which level, what the simulator says, and what you saw: one skill, on the training dummy, without buffs, with your stat screen.
- **A new class.** [Adding a class](docs/ADDING_A_CLASS.md) has the steps. Partial work helps too: cast times for a class nobody has measured are worth a lot. Message **reeedox** on Discord if you want to help with one.
- **A confusing answer.** If you used the simulator through an AI assistant and it got something wrong, tell us what you asked. `AGENTS.md` is what it reads.

**Not accepted:** anything that plays the game by itself, such as key macros or bots, and anything that reads the game's memory or network traffic. Rotations for the game's own Macro are fine. Please leave out character names.

## Building and testing

You need [Rust](https://rustup.rs), and Python 3.11 or newer for the tools.

    cargo build --release
    cargo test

Tests use the frozen files in `tests/fixtures`, so changing characters, rotations or data does not break them.

`python tools/golden.py save before` keeps everything the program prints, for every rotation and character. After a change, `save after` and `compare before after` show every difference. A change that is only about speed or tidiness must show none.

## How the source is laid out

| Code | Does |
|---|---|
| `src/main.rs` | Options and printing |
| `src/compare.rs` | Many fights: which ones, averages, gains and margins |
| `src/rotation.rs` | Rotation and casts files |
| `src/config.rs` | Characters, game numbers, and the checks on them |
| `src/class.rs` | Reads a `class.toml`; the tables and ids every other part uses |
| `src/rules.rs` | The words a `class.toml` can use for rules |
| `src/classes/` | The classes built into the program |
| `src/library.rs` | Every class with its numbers: built in, or from a `--data` folder |
| `src/engine.rs` | One fight |
| `src/damage.rs` | The damage formula and the luck of one hit. Knows no class |
| `src/party.rs` | What a support's buffs do for others |
| `tools/search.py` | Improves a rotation by itself. Sorcerer only so far |
| `examples/exact.rs` | 1,500 random characters, to the last digit, for `golden.py` |

New rules go into the data files and `src/rules.rs`, not into code for one class. A new word there should be of use to at least two classes.
