//! The classes built into the program. A new one needs its folder in data/ and a line in `ALL`; code only if it has a `Derive`.
use crate::class::Class;
use std::sync::LazyLock;

pub mod sorcerer;

/// A class that needs no code: all of it is in its files.
macro_rules! from_files {
    ($name:literal) => {
        BuiltIn {
            name: $name,
            class: || {
                static CLASS: LazyLock<Class> = LazyLock::new(|| Class::parse(include_str!(concat!("../../data/", $name, "/class.toml"))).unwrap());
                &CLASS
            },
            skills: include_str!(concat!("../../data/", $name, "/skills.toml")),
            timing: include_str!(concat!("../../data/", $name, "/timing.toml")),
            example: include_str!(concat!("../../characters/example_", $name, ".toml")),
        }
    };
}

pub struct BuiltIn {
    pub name: &'static str,
    pub class: fn() -> &'static Class,
    pub skills: &'static str,
    pub timing: &'static str,
    /// A made-up character, for whoever gives none.
    pub example: &'static str,
}
pub const ALL: &[BuiltIn] = &[
    BuiltIn {
        name: "sorcerer",
        class: sorcerer::class,
        skills: include_str!("../../data/sorcerer/skills.toml"),
        timing: include_str!("../../data/sorcerer/timing.toml"),
        example: include_str!("../../characters/example_sorcerer.toml"),
    },
    from_files!("cleric"),
    from_files!("chanter"),
];
/// Enemies, whoever attacks them.
pub const TARGETS: &str = include_str!("../../data/targets.toml");
/// The rest of a party.
pub const PARTY: &str = include_str!("../../data/party.toml");
/// Rules of the game, the same for every class.
pub const GAME: &str = include_str!("../../data/game.toml");
