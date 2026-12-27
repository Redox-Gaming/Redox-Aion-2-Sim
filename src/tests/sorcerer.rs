//! The Sorcerer's skills, damage sources and buffs as constants, so that tests can name them.
use crate::class::Class;
use std::sync::LazyLock;

/// Names for code: constants whose order must be the one in class.toml, which `class` checks.
macro_rules! ids {
    ($list:ident: $id:ident = $($v:ident $n:literal,)*) => {
        #[allow(non_upper_case_globals, dead_code)]
        pub mod $list {
            use crate::class::$id;
            #[allow(clippy::enum_variant_names)]
            enum Place { $($v),* }
            $(pub const $v: $id = $id(Place::$v as u8);)*
            pub(super) const NAMES: &[&str] = &[$($n),*];
        }
    };
}
ids! { skill: Skill =
    FlameArrow "flame_arrow",
    Burst "burst",
    Pyroclasm "pyroclasm",
    Firestorm "firestorm",
    BittercoldWind "bittercold_wind",
    Blaze "blaze",
    WintersShackles "winters_shackles",
    Wish "wish",
    Hellfire "hellfire",
    Frost "frost",
    FrostBurst "frost_burst",
    ElementEnhancement "element_enhancement",
    ColdStorm "cold_storm",
    FireWall "fire_wall",
    DelayedExplosion "delayed_explosion",
    GlacialSmite "glacial_smite",
    SteelBarrier "steel_barrier",
    WintersIllusion "winters_illusion",
    IceChain "ice_chain",
    ColdWave "cold_wave",
    AssaultBombardment "assault_bombardment",
    DivineBurst "divine_burst",
    HellfireOne "hellfire_1",
    HellfireTwo "hellfire_2",
    ArcticArmor "arctic_armor",
}
ids! { src: Src =
    FlameArrow "flame_arrow",
    Burst "burst",
    Pyroclasm "pyroclasm",
    Firestorm "firestorm",
    Bittercold "bittercold",
    Blaze "blaze",
    BlazeDelayed "blaze_delayed",
    Shackles "shackles",
    Hellfire "hellfire",
    HellfireBig "hellfire_big",
    Frost "frost",
    FrostBurst "frost_burst",
    ColdStorm "cold_storm",
    Frostbite "frostbite",
    FireWall "fire_wall",
    Embers "embers",
    DelayedExplosion "delayed_explosion",
    GlacialSmite "glacial_smite",
    FireMark "fire_mark",
    Grace "grace",
    ColdSnap "cold_snap",
    Vitality "vitality",
    Dot "dot",
    WintersIllusion "winters_illusion",
    IceChain "ice_chain",
    ColdWave "cold_wave",
    Bombardment "bombardment",
    HellfireBurn "hellfire_burn",
    DivineBurst "divine_burst",
}
ids! { buff: Buff =
    ElementEnhancement "element_enhancement",
    Wish "wish",
    Fragments "fragments",
    Overheated "overheated",
    Pyroclasm "pyroclasm",
    Vulnerable "delayed_explosion",
    FireMark "fire_mark",
    Embers "fire_wall",
    Frostbite "cold_storm",
    Frozen "frost_burst",
    Slow "slow",
    Assault "assault_bombardment",
}

/// The class as it is built in.
pub fn class() -> &'static Class {
    static CLASS: LazyLock<&'static Class> = LazyLock::new(|| {
        let c = (crate::classes::ALL.iter().find(|x| x.name == "sorcerer").unwrap().class)();
        assert!(c.skills.iter().map(|x| x.name.as_str()).eq(skill::NAMES.iter().copied()), "class.toml: skills are not those of the tests, or in another order");
        assert!(c.sources.iter().map(|x| x.name.as_str()).eq(src::NAMES.iter().copied()), "class.toml: sources are not those of the tests, or in another order");
        assert!(c.buffs.iter().map(|x| x.name.as_str()).eq(buff::NAMES.iter().copied()), "class.toml: buffs are not those of the tests, or in another order");
        c
    });
    *CLASS
}
