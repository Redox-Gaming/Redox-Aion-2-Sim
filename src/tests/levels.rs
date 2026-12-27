//! Any Sorcerer: levels of skills, passives and stigmas, what they unlock, and other targets than the dummy.
use super::{parse, close, fixture, load, opt, per_hit, play, with, BARE, FULL};
use crate::compare::{check, check_target, Settings};
use crate::config::{Character, Hit, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::rules::{Mod, Stat};
use crate::class::{Skill, Src};
use crate::tests::sorcerer::{self, buff, skill as K, src};

fn bare(changes: &[(&str, &str)]) -> Model {
    with(BARE, changes).unwrap()
}
fn refused(changes: &[(&str, &str)]) -> String {
    with(BARE, changes).err().unwrap_or_else(|| panic!("accepted: {changes:?}"))
}

/// Every tooltip seen on the reference character: Attack 5605, which rolls from 5557.9 to 5650.9. That range fits all of them.
#[test]
fn damage_is_what_the_tooltips_say() {
    let stigma = "['glacial_smite', 'assault_bombardment', 'cold_storm', 'fire_wall', 'delayed_explosion']";
    let m = bare(&[("stigmas", stigma), ("bittercold_wind", "[2]"), ("firestorm", "[4]")]);
    let one = bare(&[("bittercold_wind", "[1]")]);
    let low = |k: &str, level: &str| bare(&[("stigmas", stigma), (k, level)]);
    let (ice5, smite1, bomb1) = (low("ice_chain", "5"), low("glacial_smite", "1"), low("assault_bombardment", "1"));
    let s = |m: &Model, k: Skill| m.skills[k].hit;
    let p = |name: &str| m.effects[name].clone();
    for (what, hit, lowest, highest) in [
        ("Flame Arrow 20", s(&m, K::FlameArrow), 4349.0, 4408.0),
        ("Burst 20", s(&m, K::Burst), 4846.0, 4911.0),
        ("Pyroclasm 20", s(&m, K::Pyroclasm), 5653.0, 5729.0),
        ("Bittercold Wind 20, one target", s(&one, K::BittercoldWind).times(20.0), 0.0, 113240.0),
        ("Bittercold Wind 20, four targets", s(&m, K::BittercoldWind).times(20.0 * 1.05), 93840.0, 0.0),
        ("Firestorm 16, first ball", s(&m, K::Firestorm).times(5.0 * 1.15), 17660.0, 0.0),
        ("Firestorm 16, last ball", s(&m, K::Firestorm).times(5.0 * 1.75), 0.0, 27245.0),
        ("Blaze 17", s(&m, K::Blaze), 15678.0, 15893.0),
        ("Blaze 17, delayed", p("blaze_delayed").hit, 7840.0, 7948.0),
        ("Winter's Shackles 20", s(&m, K::WintersShackles), 37670.0, 38171.0),
        ("Winter's Illusion 20", s(&m, K::WintersIllusion), 45204.0, 45805.0),
        ("Hellfire 20, charge 1", s(&m, K::HellfireOne), 31234.0, 0.0),
        ("Hellfire 20, charge 3", s(&m, K::Hellfire).times(2.0), 0.0, 94932.0),
        ("Hellfire 20, burn at charge 1", p("hellfire_burn").tick_hit.times(1.0 / 3.0), 1567.0, 0.0),
        ("Hellfire 20, burn at charge 3", p("hellfire_burn").tick_hit, 0.0, 4765.0),
        ("Frost 8", s(&m, K::Frost), 5930.0, 6017.0),
        ("Frost Burst 14", s(&m, K::FrostBurst), 10480.0, 10625.0),
        ("Ice Chain 5", s(&ice5, K::IceChain), 5401.0, 5487.0),
        ("Ice Chain 14", s(&m, K::IceChain), 6077.0, 6163.0),
        ("Cold Wave 5", s(&ice5, K::ColdWave), 6011.0, 6107.0),
        ("Cold Storm 20", s(&m, K::ColdStorm), 11539.0, 11688.0),
        ("Cold Storm 20, extra", p("frostbite").hit, 5192.0, 5259.0),
        ("Cold Storm 20, burn", p("frostbite").tick_hit, 576.0, 584.0),
        ("Fire Wall 20", s(&m, K::FireWall).times(5.0), 15865.0, 16070.0),
        ("Fire Wall 20, extra", p("embers").hit, 7616.0, 7714.0),
        ("Fire Wall 20, burn", p("embers").tick_hit, 793.0, 803.0),
        ("Delayed Explosion 20", s(&m, K::DelayedExplosion), 13631.0, 13807.0),
        ("Glacial Smite 1", s(&smite1, K::GlacialSmite), 15372.0, 15604.0),
        ("Glacial Smite 20, one target", s(&m, K::GlacialSmite), 18932.0, 0.0),
        ("Assault Bombardment 1", s(&bomb1, K::AssaultBombardment), 9223.0, 9362.0),
        ("Fire Mark 14", p("fire_mark").hit, 3545.0, 3597.0),
        ("Cold Snap 17", p("cold_snap").hit, 1578.0, 1599.0),
        ("Grace of Enhancement 15", p("grace").hit, 1887.0, 1912.0),
        ("Vitality Evaporation 18", p("vitality").hit, 2795.0, 2831.0),
    ] {
        for (attack, tooltip) in [(5557.9, lowest), (5650.9, highest)] {
            let x: f64 = hit.with(attack);
            // Tooltips have no decimals.
            assert!(tooltip == 0.0 || (x - tooltip).abs() < 1.0f64.max(0.001 * tooltip), "{what}: {x} against {tooltip}");
        }
    }
    assert_eq!(m.numbers["vitality.min_target_hp"], 53.0);
    assert_eq!((m.numbers["mp_on_hit"], m.numbers["ee_element"]), (75.0, 20.0));
    assert_eq!(enhancement(&m), (0.0, 0.0, 1.0));
}
/// What Element Enhancement adds to the damage boosts and to Double, and what it multiplies Grace of Enhancement by.
fn enhancement(m: &Model) -> (f64, f64, f64) {
    let r = &m.rules;
    let on = |v: &[Mod], stat: Stat| v.iter().filter(|x| x.stat == stat && x.during == buff::ElementEnhancement && x.mp_below > 100.0).map(|x| x.x).collect::<Vec<_>>();
    let grace = src::Grace;
    (on(&r.reading[grace], Stat::Boost).iter().sum(), on(&r.landing[grace], Stat::Double).iter().sum(), on(&r.scaling[grace], Stat::HitTimes).iter().product())
}
#[test]
fn stigma_bonuses_come_with_levels() {
    let at = |k: Skill, level: i64| bare(&[("stigmas", &format!("['{}']", sorcerer::class().skills[k].name)), (sorcerer::class().skills[k].name.as_str(), &level.to_string()), ("cooldown_reduction", "0.0"), ("mp_cost_reduction", "0.0")]);
    // Element Enhancement: Robe of Flame 28 gives half of its 28 points and of 5.6 Double, Grace half of its 20.
    for (level, element, pve, double, grace, lasts) in [(9, 20.0, 0.0, 0.0, 1.0, 14.0), (10, 20.0, 14.0, 2.8, 1.0, 14.5), (15, 20.0, 24.0, 2.8, 1.5, 17.0), (20, 30.0, 24.0, 2.8, 1.5, 20.0)] {
        let m = at(K::ElementEnhancement, level);
        for (x, want) in [(m.numbers["ee_element"], element), (enhancement(&m).0, pve), (enhancement(&m).1, double), (enhancement(&m).2, grace), (m.skills[K::ElementEnhancement].lasts, lasts)] {
            assert!((x - want).abs() < 1e-9, "level {level}: {x} against {want}");
        }
        let o = play(&m, &[(0.0, K::ElementEnhancement)], 30.0);
        close(o.uptime[buff::ElementEnhancement], lasts, 1e-9);
    }
    // Hits, extra hits set off by a Bittercold Wind, and seconds of burn.
    let wall = |k: Skill, level: i64, s: Src, extra: Src| {
        let o = play(&at(k, level), &[(0.0, k), (4.0, K::BittercoldWind)], 40.0);
        (o.hits[s], o.hits[extra] > 0, o.hits[src::Dot])
    };
    for (level, want) in [(4, (9, false, 10)), (5, (9, true, 10)), (14, (9, true, 10)), (15, (15, true, 10)), (20, (15, true, 20))] {
        assert_eq!(wall(K::FireWall, level, src::FireWall, src::Embers), want, "Fire Wall {level}");
    }
    for (level, want) in [(4, (1, false, 10)), (5, (1, true, 10)), (19, (1, true, 10)), (20, (1, true, 20))] {
        assert_eq!(wall(K::ColdStorm, level, src::ColdStorm, src::Frostbite), want, "Cold Storm {level}");
    }
    // Cooldowns, MP and the rest.
    for (k, level, cooldown, mp) in [
        (K::DelayedExplosion, 4, 30.0, 200.0),
        (K::DelayedExplosion, 5, 30.0, -200.0),
        (K::DelayedExplosion, 10, 20.0, -200.0),
        (K::GlacialSmite, 9, 90.0, 200.0),
        (K::GlacialSmite, 10, 60.0, 200.0),
        (K::DivineBurst, 10, 60.0, 200.0),
        (K::SteelBarrier, 19, 60.0, 0.0),
        (K::SteelBarrier, 20, 45.0, 0.0),
        (K::ArcticArmor, 1, 90.0, 0.0),
        (K::ArcticArmor, 2, 89.0, 0.0),
        (K::ArcticArmor, 20, 71.0, 0.0),
    ] {
        let m = at(k, level);
        assert_eq!((m.cooldown[k].round(), m.skills[k].mp), (cooldown, mp), "{} {level}", sorcerer::class().skills[k].name);
    }
    let after = |k: Skill, level: i64| per_hit(&play(&at(k, level), &[(0.0, k), (1.0, K::Blaze)], 3.0), src::Blaze) / per_hit(&play(&at(k, level), &[(1.0, K::Blaze)], 3.0), src::Blaze);
    close(after(K::DelayedExplosion, 19), 1.15, 1e-9);
    close(after(K::DelayedExplosion, 20), 1.25, 1e-9);
    close(after(K::AssaultBombardment, 4), 1.0, 1e-9);
    assert!(after(K::AssaultBombardment, 5) > 1.1);
    let smite = |level| at(K::GlacialSmite, level).skills[K::GlacialSmite].hit;
    close(smite(4).with(5605.0), 2.5 * 5605.0 + 2116.0, 1e-9);
    close(smite(5).with(5605.0), 1.05 * (2.5 * 5605.0 + 2317.0), 1e-9);
    // Always four extra hits, 1.05 times each, only from level 20.
    let four = |level| {
        let o = play(&bare(&[("stigmas", "['glacial_smite']"), ("glacial_smite", level), ("multi_hit", "0.0"), ("boss", "true"), ("multi_hit_resist", "100.0")]), &[(0.0, K::GlacialSmite)], 1.0);
        o.by[src::GlacialSmite] / o.neutral[src::GlacialSmite]
    };
    close(four("20") / four("19"), 1.05f64.powi(4), 1e-9);
}
#[test]
fn specialisations_open_with_levels() {
    for (level, spec, says) in [
        ("7", "[1]", "blaze has 1 specialisations, at most 0 fit at level 7"),
        ("8", "[1, 2]", "at most 1 fit at level 8"),
        ("11", "[4]", "blaze 4 opens at level 12; yours is 11"),
        ("15", "[3, 5]", "blaze 5 opens at level 16; yours is 15"),
        ("19", "[1, 2, 3]", "at most 2 fit at level 19"),
    ] {
        let e = with(BARE, &[("blaze", "[]"), ("blaze", level), ("blaze", spec)]).err().unwrap();
        assert!(e.contains(says), "{e}");
    }
    for (level, spec) in [("8", "[3]"), ("12", "[3, 4]"), ("16", "[4, 5]"), ("20", "[3, 4, 5]")] {
        assert!(with(BARE, &[("blaze", level), ("blaze", spec)]).is_ok(), "{level} {spec}");
    }
}
#[test]
fn levels_are_never_guessed() {
    let read = |from: &str, to: &str| {
        let text = fixture(&format!("{BARE}.toml"));
        assert!(text.contains(from), "{from}");
        Character::parse(&text.replace(from, to)).and_then(|c| Model::new(&c, &super::DATA).map(|m| m.notes))
    };
    let e = read("wish = 20\n", "").and_then(|_| read("vitality = 18", "# ")).err().unwrap();
    assert!(e.starts_with("levels: wish missing; give the level"), "{e}");
    assert!(read("[levels]", "[level]").err().unwrap().contains("level"));
    assert!(read("[stigmas]", "[stigma]").err().unwrap().contains("stigma"));
    for (key, value, says) in [
        ("wish", "41", "levels.wish = 41: must be between 0 (not learned) and 40"),
        ("grace", "-1", "levels.grace = -1"),
        ("burst", "20", "levels: burst has the level of flame_arrow; leave it out"),
        ("wnish", "20", "levels: unknown skill wnish; use flame_arrow, firestorm"),
        ("cold_storm", "26", "stigmas.cold_storm = 26: must be between 1 and 25"),
        ("cold_storm", "0", "stigmas.cold_storm = 0"),
        ("power_shard", "7", "consumables.power_shard = 7: must be 0, 5 or 10"),
    ] {
        let e = refused(&[(key, value)]);
        assert!(e.contains(says), "{e}");
    }
    let e = read("wish = 20\n", "wish = 20\nfire_wall = 20\n").err().unwrap();
    assert!(e.contains("fire_wall; it is a stigma; list it under [stigmas]"), "{e}");
    // Others only fill slots. This build has five.
    let other = |n: &str| read("steel_barrier = 20", &format!("steel_barrier = 20\nother = {n}"));
    assert_eq!(other("1").unwrap(), Vec::<String>::new());
    assert_eq!(other("2").err().unwrap(), "7 stigmas, at most 6 fit");
}
#[test]
fn what_is_not_learned_does_nothing() {
    let m = bare(&[("fire_mark", "0"), ("grace", "0"), ("cold_snap", "0"), ("vitality", "0"), ("absorb_essence", "0"), ("frost_burst", "0"), ("frost_burst", "[]")]);
    let o = play(&m, &[(0.0, K::ColdStorm), (2.0, K::BittercoldWind), (4.0, K::Firestorm), (5.0, K::Firestorm)], 8.0);
    for s in [src::FireMark, src::Grace, src::ColdSnap, src::Vitality] {
        assert_eq!(o.hits[s], 0, "{s:?}");
    }
    assert_eq!(m.numbers["mp_on_hit"], 0.0);
    let e = check(&m, &parse("t", "frost_burst\nflame_arrow_chain").unwrap()).err().unwrap();
    assert!(e.contains("Missing: the skill Frost Burst"), "{e}");
    // A cast from a log that the build does not have is not passed over in silence.
    assert_eq!(play(&m, &[(0.0, K::GlacialSmite)], 2.0).warnings, ["this build does not have Glacial Smite"]);
}
#[test]
fn a_higher_level_never_lowers_damage() {
    let casts = [
        (0.0, K::ElementEnhancement), (0.2, K::Wish), (0.5, K::FireWall), (1.0, K::ColdStorm), (2.0, K::DelayedExplosion), (2.5, K::Hellfire), (3.0, K::Firestorm),
        (4.0, K::AssaultBombardment), (4.5, K::Hellfire), (5.0, K::WintersShackles), (5.5, K::WintersIllusion), (6.0, K::BittercoldWind), (7.0, K::FlameArrow),
        (7.4, K::Burst), (7.8, K::Pyroclasm), (8.4, K::Blaze), (9.0, K::Frost), (9.5, K::FrostBurst), (10.0, K::IceChain), (10.6, K::ColdWave), (11.0, K::GlacialSmite),
        (13.0, K::HellfireOne), (15.0, K::HellfireTwo), (16.0, K::ArcticArmor), (17.0, K::FlameArrow), (18.0, K::Firestorm), (19.5, K::Blaze), (22.0, K::BittercoldWind),
        (30.0, K::Firestorm), (32.0, K::DelayedExplosion),
    ];
    let mut file: toml::Table = fixture(&format!("{BARE}.toml")).parse().unwrap();
    file.insert("specs".into(), toml::Table::new().into());
    file["stats"].as_table_mut().unwrap().insert("max_mp".into(), 900.0.into());
    file["stigmas"] = ["element_enhancement", "cold_storm", "fire_wall", "delayed_explosion", "glacial_smite", "assault_bombardment"].map(|x| (x.to_string(), toml::Value::from(20))).into_iter().collect::<toml::Table>().into();
    let total = |file: &toml::Table| {
        let m = Model::new(&file.clone().try_into().unwrap(), &super::DATA).unwrap();
        (0..10).map(|i| Sim::new(&m, Options { end_hp: 0.0, ..opt(40.0) }, i).replay(&casts).damage).sum::<f64>()
    };
    for (table, highest) in [("levels", 40), ("stigmas", 25)] {
        for name in file[table].as_table().unwrap().keys().cloned().collect::<Vec<_>>() {
            let mut f = file.clone();
            let mut before = 0.0;
            for level in 1..=highest {
                f[table][&name] = level.into();
                let now = total(&f);
                assert!(now >= before * (1.0 - 1e-12), "{name} {level}: {now} after {before}");
                before = now;
            }
        }
    }
}
/// A made-up beginner, with everything worked out by hand from the page's numbers.
#[test]
fn a_low_level_character() {
    let text = "
name = 'Beginner'
[stats]
critical_hit = 300
crit_damage_boost = 0
double = 5
perfect = 5
multi_hit = 0
cooldown_reduction = 0
combat_speed = 10
attack = 1000
gear_attack = 800
attack_increase = 0
pve_attack = 20
front_attack = 5
weapon_damage_boost = 0
power_shard_damage_boost = 0
damage_boost = 3
pve_damage_boost = 7
max_mp = 1200
mp_regen = 20
mp_cost_reduction = 0
[levels]
flame_arrow = 8
firestorm = 7
bittercold_wind = 6
blaze = 5
winters_shackles = 4
wish = 3
hellfire = 2
frost = 1
frost_burst = 0
ice_chain = 9
fire_mark = 6
cold_snap = 4
robe_of_flame = 3
grace = 0
vitality = 0
absorb_essence = 2
robe_of_earth = 1
[stigmas]
element_enhancement = 4
fire_wall = 1
[specs]
flame_arrow = [3]
";
    let m = Model::new(&Character::parse(text).unwrap(), &super::DATA).unwrap();
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    // 1000 and 25 more, less the 175 of the dummy's defense. The boosts are 10%.
    let hit = |ratio: f64, number: f64| (850.0 * ratio + number) * 1.1;
    let neutral = |c: &[(f64, Skill)], s: Src| per_hit(&play(&m, c, 5.0), s);
    for (k, s, want) in [
        (K::FlameArrow, src::FlameArrow, hit(0.63, 346.0)),
        (K::Burst, src::Burst, hit(0.7025, 383.0)),
        (K::Firestorm, src::Firestorm, hit(2.31 / 5.0, 4970.0 / 25.0)),
        (K::Blaze, src::Blaze, hit(2.3185, 777.0)),
        (K::HellfireOne, src::Hellfire, hit(4.4105, 1898.0)),
        (K::Hellfire, src::Hellfire, hit(4.4105 * 1.5, 1898.0 * 1.5)),
        (K::ColdWave, src::ColdWave, hit(1.03, 633.0)),
        // Summons get no Front Attack: 845.
        (K::BittercoldWind, src::Bittercold, (845.0 * 12.94 / 20.0 + 111400.0 / 400.0) * 1.1),
        (K::FireWall, src::FireWall, (845.0 * 0.44 + 260.0) * 1.1),
    ] {
        close(neutral(&[(0.0, k)], s), want, 1e-9);
    }
    // Element Enhancement 4: 20% to fire and nothing through passives.
    close(neutral(&[(0.0, K::ElementEnhancement), (1.0, K::FlameArrow)], src::FlameArrow), 1.2 * hit(0.63, 346.0), 1e-9);
    assert_eq!((m.skills[K::Wish].lasts, m.skills[K::ElementEnhancement].lasts, m.numbers["mp_on_hit"]), (11.0, 11.5, 30.0));
    // Critical Hit 300, less the 105 of Robe of Earth below half of the MP.
    assert_eq!((m.crit_chance(m.critical_hit), m.crit_chance(m.critical_hit + m.numbers["earth_lost"])), (0.3, 0.195));
    let low = |mp: &str| Model::new(&Character::parse(&text.replace("max_mp = 1200", mp)).unwrap(), &super::DATA).unwrap();
    let crit = |m: &Model| {
        let o = play(m, &[(0.0, K::Firestorm)], 1.0);
        o.by[src::Firestorm] / o.neutral[src::Firestorm]
    };
    // 250 MP for Firestorm leaves 79% of 1200 and 29% of 350.
    close(crit(&low("max_mp = 350")) / crit(&m), 1.0975 / 1.15, 1e-9);
    let o: Outcome = Sim::new(&m, opt(60.0), 1).run(&parse("t", "element_enhancement\nwish\nfire_wall\nhellfire\nfirestorm\nblaze\nflame_arrow_chain").unwrap());
    assert!(o.warnings.is_empty() && o.damage > 0.0 && o.casts[K::Hellfire] == 2, "{:?}", o.casts);
}
#[test]
fn bosses() {
    let shot = [(0.0, K::FlameArrow)];
    let hit = |changes: &[(&str, &str)]| play(&bare(changes), &shot, 1.0).neutral[src::FlameArrow];
    let stats = [("boss_attack", "122.0"), ("boss_damage_boost", "9.0")];
    // They do nothing on the dummy.
    assert_eq!(hit(&stats), hit(&[("boss_attack", "0.0"), ("boss_damage_boost", "0.0")]));
    let boss = [&stats[..], &[("boss", "true")]].concat();
    let gear = 3276.0 * 0.32 * 1.369 + 5605.0 + 324.0 + 34.0 - 175.0;
    close(hit(&boss) / hit(&stats), (0.63 * (gear + 122.0) + 848.0) / (0.63 * gear + 848.0) * 2.345 / 2.255, 1e-9);
    // Resists take points off; critical hit resist takes 1% for 10.
    let m = bare(&[("boss", "true"), ("double_resist", "24.0"), ("multi_hit_resist", "10.0"), ("perfect_resist", "30.0"), ("crit_resist", "1485.0")]);
    assert_eq!((m.double.round(), m.multi_hit.round(), m.perfect.round(), m.crit_chance(m.critical_hit), m.crit_chance(m.critical_hit + m.numbers["earth_lost"])), (5.0, 34.0, -9.0, 0.3, 0.12));
    let ratio = |m: &Model, k: Skill, s: Src| {
        let o = play(m, &[(0.0, k)], 5.0);
        o.by[s] / o.neutral[s]
    };
    // An explosion has no Multi-Hit. Perfect is below 0, which counts as 0.
    close(ratio(&m, K::DelayedExplosion, src::DelayedExplosion), (1.0 + 0.3 * 0.677) * 1.052, 1e-9);
    // Rolled for real it is the same on average.
    let rolled = |i| Sim::new(&m, Options { luck: true, ..opt(5.0) }, i).replay(&[(0.0, K::DelayedExplosion)]).damage;
    close((0..40000).map(rolled).sum::<f64>() / 40000.0, play(&m, &[(0.0, K::DelayedExplosion)], 5.0).damage, 0.008);
    // Notes: a guess is named, and so is a resist that does not count.
    assert!(m.notes[0].contains("no defense set"), "{:?}", m.notes);
    let m = bare(&[("double_resist", "24.0")]);
    assert!(m.double == 29.2 && m.notes[0].contains("only with boss = true"), "{:?}", m.notes);
    assert!(refused(&[("double_resist", "101.0")]).contains("target.double_resist = 101"));
    let dummy = Settings { dummy: true, ..Default::default() };
    assert!(check_target(&dummy, &bare(&boss)).err().unwrap().contains("boss = true"));
    assert!(check_target(&dummy, &load(FULL)).is_ok());
}
/// Eternal Ludra, 2026-12-23: a flat loss per cast, split over its hits, and points off your boosts and crits.
#[test]
fn boss_defense() {
    let boss = [("boss", "true"), ("defense", "900.0"), ("damage_tolerance", "100.0"), ("crit_damage_tolerance", "9.5")];
    let m = bare(&boss);
    let one = |k: Skill, s: Src| {
        let o = play(&m, &[(0.0, k)], 1.0);
        o.neutral[s] / o.hits[s] as f64
    };
    let gear = 3276.0 * 0.32 * 1.369 + 5605.0 + 324.0 + 34.0 + 122.0;
    close(one(K::FlameArrow, src::FlameArrow), (0.63 * gear + 848.0 - 900.0) * 1.345, 1e-6);
    // Five fireballs, 1.45 times on average: a fifth of the defense each.
    let soft = bare(&[("boss", "true"), ("defense", "0.001"), ("damage_tolerance", "100.0")]);
    let o = play(&soft, &[(0.0, K::Firestorm)], 1.0);
    let ramp = if m.spec(K::Firestorm, 5) { 1.45 } else { 1.0 };
    close(o.neutral[src::Firestorm] / o.hits[src::Firestorm] as f64 - one(K::Firestorm, src::Firestorm), 180.0 * ramp * 1.345, 1e-3);
    // More defense than a hit has leaves nothing, never less than that.
    let wall = bare(&[("boss", "true"), ("defense", "1000000.0")]);
    assert_eq!(play(&wall, &[(0.0, K::FlameArrow)], 1.0).damage, 0.0);
    close(m.stats.crit_damage_boost, 8.2, 1e-9);
    assert!(bare(&[("defense", "900.0")]).notes[0].contains("only with boss = true"));
}
#[test]
fn power_shards() {
    let shard = |x: &str| with(FULL, &[("power_shard", x)]).unwrap().shard;
    assert_eq!((shard("false"), shard("0"), shard("0.0")), (1.0, 1.0, 1.0));
    // Plus 1 point for each 100 of Power Shard Damage Boost: 1.37.
    close(shard("5"), 1.0637, 1e-12);
    assert_eq!((shard("10"), shard("10.0")), (shard("true"), shard("true")));
    close(shard("true"), 1.1137, 1e-12);
    assert_eq!(Hit { ratio: 2.0, flat: 3.0, guard: 0.0 }.times(2.0).with(10.0), 46.0);
}
