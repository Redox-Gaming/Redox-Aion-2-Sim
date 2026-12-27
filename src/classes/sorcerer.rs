//! What the Sorcerer needs besides its files: a few numbers that depend on several levels at once.
use crate::class::Class;
use crate::rules::{Derive, Numbers};
use std::sync::LazyLock;

/// Names for code: constants whose order must be the one in class.toml, which `class` checks.
macro_rules! ids {
    ($list:ident: $id:ident = $($v:ident $n:literal,)*) => {
        #[allow(non_upper_case_globals)]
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

/// Numbers that depend on the levels of several things at once.
fn derive(level: &dyn Fn(&str) -> i64, n: &mut Numbers) {
    let from_level_1 = |name: &str, first: f64, more: f64| if level(name) > 0 { first + more * (level(name) - 1) as f64 } else { 0.0 };
    // Element Enhancement makes two passives 1.5 times as strong. The stat screen has them once, so half of them comes on top.
    let more = |least: i64| if level("element_enhancement") >= least { n["ee_passives"] - 1.0 } else { 0.0 };
    let (robe, grace) = (more(10), more(15));
    let grace_pve = if level("grace") > 0 { n["grace_pve"] } else { 0.0 };
    let flame = level("robe_of_flame") as f64;
    let new = [
        ("ee_boost", robe * n["robe_of_flame_pve"] * flame + grace * grace_pve),
        ("ee_double", robe * n["robe_of_flame_double"] * flame),
        ("ee_grace", 1.0 + grace),
        ("grace_lost", -grace_pve),
        ("grace_lost_ee", -(grace_pve * (1.0 + grace))),
        ("earth_lost", -from_level_1("robe_of_earth", n["robe_of_earth_crit"], n["robe_of_earth_crit_per_level"])),
        ("mp_on_hit", from_level_1("absorb_essence", n["absorb_essence_mp"], n["absorb_essence_mp_per_level"])),
    ];
    n.extend(new.map(|(name, x)| (name.to_string(), x)));
}
const READS: &[&str] = &[
    "ee_passives", "grace_pve", "robe_of_flame_pve", "robe_of_flame_double", "robe_of_earth_crit", "robe_of_earth_crit_per_level", "absorb_essence_mp",
    "absorb_essence_mp_per_level",
];

/// The Sorcerer, as in data/sorcerer/class.toml when the program was built.
pub fn class() -> &'static Class {
    static CLASS: LazyLock<Class> = LazyLock::new(|| {
        let mut c = Class::parse(include_str!("../../data/sorcerer/class.toml")).unwrap();
        c.derive = Some(Derive { reads: READS, run: derive });
        assert!(c.skills.iter().map(|x| x.name.as_str()).eq(skill::NAMES.iter().copied()), "class.toml: skills are not those of the code, or in another order");
        assert!(c.sources.iter().map(|x| x.name.as_str()).eq(src::NAMES.iter().copied()), "class.toml: sources are not those of the code, or in another order");
        assert!(c.buffs.iter().map(|x| x.name.as_str()).eq(buff::NAMES.iter().copied()), "class.toml: buffs are not those of the code, or in another order");
        c
    });
    &CLASS
}
