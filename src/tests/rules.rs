//! The rules one by one, with numbers worked out by hand from the stats and tooltips in tests/fixtures.
//! Each of these was picked because a planted mistake went unnoticed without it.
use super::{expr, parse, close, load, opt, play, rotation, with};
use crate::config::Model;
use crate::engine::{Options, Outcome, Sim};
use crate::rotation::{Rotation, Var};
use crate::class::{Skill, Src};
use crate::classes::sorcerer::{self, buff, skill as K, src::*};

type Changes<'a> = &'a [(&'a str, &'a str)];

/// The build without consumables, with some lines changed.
fn plain(changes: Changes) -> Model {
    with("reference_no_consumables", changes).unwrap()
}
fn rules(text: &str) -> Rotation {
    parse("t", text).unwrap()
}
/// Damage of one hit before crit, Double, Perfect and Multi-Hit.
fn hit(o: &Outcome, s: Src) -> f64 {
    assert!(o.hits[s] > 0, "{s:?} never hit");
    o.neutral[s] / o.hits[s] as f64
}
/// What those four add on average, as a multiplier.
fn roll(o: &Outcome, s: Src) -> f64 {
    hit(o, s);
    o.by[s] / o.neutral[s]
}
fn all_ready(m: &Model, c: &[(f64, Skill)]) -> bool {
    play(m, c, 60.0).warnings.is_empty()
}

#[test]
fn rolls_of_every_source() {
    let all = [
        ("hellfire", "[2, 5]"),
        ("winters_shackles", "[3, 4, 5]"),
        ("stigmas", "['cold_storm', 'fire_wall', 'delayed_explosion', 'glacial_smite', 'assault_bombardment']"),
    ];
    let casts = [
        (0.0, K::FireWall), (0.5, K::ColdStorm), (2.0, K::FlameArrow), (2.5, K::Burst), (3.0, K::Pyroclasm), (4.0, K::Blaze), (5.0, K::Firestorm),
        (6.0, K::BittercoldWind), (8.0, K::WintersShackles), (8.5, K::WintersIllusion), (9.0, K::Hellfire), (12.0, K::Hellfire), (14.0, K::Frost),
        (14.5, K::FrostBurst), (15.0, K::GlacialSmite), (16.0, K::IceChain), (17.0, K::ColdWave), (18.0, K::DelayedExplosion), (23.0, K::AssaultBombardment),
    ];
    let o = play(&plain(&all), &casts, 40.0);
    // Critical Hit 1785 is past the cap of 50%. A crit does 1.5 + 0.177 times, 1.2 + 0.177 for summons.
    let (crit, summon) = (1.0 + 0.5 * 0.677, 1.0 + 0.5 * 0.377);
    // Double 29.2% for 2 times, Perfect 21.1% for 1.057 times.
    let both = 1.292 * (1.0 + 0.211 * 0.057);
    // Multi-Hit: 1.05 times for each of 1 to 4 extra hits, each next one with a chance of 75%.
    let e = 1.05f64;
    let extra = 0.25 * e + 0.75 * 0.25 * e.powi(2) + 0.75 * 0.75 * 0.25 * e.powi(3) + 0.75f64.powi(3) * e.powi(4);
    let multi = |chance: f64| 1.0 + chance * (extra - 1.0);
    // 23.9% on the stat screen and 20 hidden points; Flame Arrow 3 adds 50.
    let (usual, arrow, always) = (multi(0.439), multi(0.939), e.powi(4));
    for (s, c, m) in [
        (FlameArrow, crit, arrow), (Burst, crit, arrow), (Pyroclasm, crit, arrow), (Firestorm, crit, usual), (Bittercold, 1.377, usual), (Blaze, crit, usual),
        (Shackles, crit, usual), (WintersIllusion, crit, usual), (Hellfire, crit, usual), (HellfireBig, crit, usual), (Frost, crit, usual), (FrostBurst, crit, usual),
        (IceChain, crit, usual), (ColdWave, crit, usual), (Bombardment, crit, usual), (GlacialSmite, crit, always), (ColdStorm, summon, usual), (FireWall, summon, usual),
        // Triggered damage never gets Multi-Hit.
        (BlazeDelayed, crit, 1.0), (Frostbite, crit, 1.0), (Embers, crit, 1.0), (DelayedExplosion, crit, 1.0), (Vitality, crit, 1.0), (FireMark, crit, 1.0), (Grace, crit, 1.0),
        (ColdSnap, crit, 1.0),
    ] {
        close(roll(&o, s), c * m * both, 1e-6);
    }
    for s in [Dot, HellfireBurn] {
        close(roll(&o, s), 1.0, 1e-9);
    }
    // The other specialisations that touch these rolls.
    let m = plain(&[("blaze", "[3, 4]"), ("frost_burst", "[4]"), ("flame_arrow", "[4]"), ("bittercold_wind", "[1]"), ("hellfire", "[4]")]);
    let o = play(&m, &[(0.0, K::FlameArrow), (1.0, K::Blaze), (2.0, K::FrostBurst), (3.0, K::BittercoldWind), (5.0, K::Hellfire)], 9.0);
    for (s, c, m) in [(FlameArrow, crit, usual), (Blaze, crit, always), (FrostBurst, 1.677, usual), (Bittercold, summon, usual), (Hellfire, crit, always)] {
        close(roll(&o, s), c * m * both, 1e-6);
    }
    // Element Enhancement adds 2.8 points of Double.
    let o = play(&m, &[(0.0, K::ElementEnhancement), (1.0, K::FlameArrow)], 3.0);
    close(roll(&o, FlameArrow), crit * usual * both / 1.292 * 1.32, 1e-6);
}
/// What each buff does to a fire hit, a water hit, and triggered hits of both kinds.
#[test]
fn every_buff_on_fire_and_water() {
    let m = plain(&[]);
    let probe = |before: &[(f64, Skill)]| {
        let mut c = vec![(0.0, K::FireWall), (0.4, K::ColdStorm)];
        c.extend_from_slice(before);
        let without = play(&m, &c, 10.0);
        c.extend([(8.0, K::FlameArrow), (9.0, K::FrostBurst)]);
        let with = play(&m, &c, 10.0);
        // Only what the two probes and their triggers did.
        [FlameArrow, FrostBurst, Embers, Frostbite].map(|s| {
            (with.neutral[s] - without.neutral[s]) / (with.hits[s] - without.hits[s]).max(1) as f64
        })
    };
    let none = probe(&[]);
    let check = |buff: Skill, want: [f64; 4]| {
        let x = probe(&[(6.0, buff)]);
        for i in 0..4 {
            close(x[i] / none[i], want[i], 1e-6);
        }
    };
    check(K::Pyroclasm, [1.05, 1.0, 1.05, 1.0]);
    // The damage boosts on the stat screen: 1 + 48.2% + 77.3%. Fragments adds 7 points, and 7% to water.
    let pile = 2.255;
    let f = (pile + 0.07) / pile;
    check(K::WintersShackles, [f, f * 1.07, f, f * 1.07]);
    // 24 points, and 30% to fire and water.
    let ee = 1.3 * (pile + 0.24) / pile;
    check(K::ElementEnhancement, [ee; 4]);
    // Grace's own damage grows 1.5 times on top.
    let grace = |c: &[(f64, Skill)]| (0..40).map(|s| Sim::new(&m, opt(4.0), s).replay(c)).find(|o| o.hits[Grace] > 0).map(|o| hit(&o, Grace)).unwrap();
    close(grace(&[(0.0, K::ElementEnhancement), (1.0, K::FlameArrow)]) / grace(&[(1.0, K::FlameArrow)]), 1.5 * ee, 1e-6);
    // Summons get no Front Attack.
    let c = [(0.0, K::FireWall), (1.0, K::ColdStorm), (3.0, K::BittercoldWind), (5.0, K::FlameArrow)];
    let (a, b) = (play(&plain(&[("front_attack", "1000.0")]), &c, 8.0), play(&m, &c, 8.0));
    for s in [FireWall, ColdStorm, Bittercold] {
        close(hit(&a, s), hit(&b, s), 1e-9);
    }
    assert!(hit(&a, FlameArrow) > 1.05 * hit(&b, FlameArrow));
    // Below 25% MP the 20 points of Grace go. Shackles costs 168.6, which leaves 23% of 220 and 33% of 250.
    let at = |max: &str| hit(&play(&plain(&[("max_mp", max), ("mp_regen", "0.0")]), &[(0.0, K::WintersShackles)], 1.0), Shackles);
    close(at("220.0") / at("4883.0"), (pile - 0.2) / pile, 1e-6);
    close(at("250.0") / at("4883.0"), 1.0, 1e-9);
}
/// Chances, limits and how long they last. Tooltips: Grace 50% once a second, Fire Mark 20%, Cold Snap 50%, Frost Burst 7%.
#[test]
fn triggers() {
    let m = plain(&[("stigmas", "['cold_storm', 'fire_wall']")]);
    let fights = |c: &[(f64, Skill)], length: f64| (0..4000).map(|i| Sim::new(&m, opt(length), i).replay(c)).collect::<Vec<_>>();
    let rate = |c: &[(f64, Skill)], length: f64, s: Src, want: f64| {
        let x = fights(c, length).iter().map(|o| o.hits[s]).sum::<u32>() as f64 / 4000.0;
        assert!((x - want).abs() < 0.035, "{s:?} after {c:?}: {x} against {want}");
    };
    rate(&[(0.0, K::FlameArrow)], 1.0, Grace, 0.5);
    // 20 hits in 0.95 s: certain, and only once.
    rate(&[(0.0, K::BittercoldWind)], 1.52, Grace, 1.0);
    // The first fire hit marks the target for 5 s, the next one can trigger it.
    rate(&[(0.0, K::FlameArrow), (1.0, K::FlameArrow)], 2.0, FireMark, 0.2);
    rate(&[(0.0, K::FlameArrow), (4.8, K::FlameArrow)], 6.0, FireMark, 0.2);
    rate(&[(0.0, K::FlameArrow), (5.2, K::FlameArrow)], 7.0, FireMark, 0.0);
    rate(&[(0.0, K::FlameArrow), (0.1, K::Firestorm), (0.15, K::Firestorm), (0.2, K::Firestorm), (0.25, K::Firestorm)], 1.3, FireMark, 1.0);
    // Cold Snap needs a slowed target or Cold Storm's debuff.
    rate(&[(0.0, K::FlameArrow)], 1.0, ColdSnap, 0.0);
    rate(&[(0.0, K::WintersShackles), (1.0, K::FlameArrow)], 2.0, ColdSnap, 0.5);
    rate(&[(0.0, K::ColdStorm), (3.0, K::FlameArrow)], 4.0, ColdSnap, 0.5);
    let frozen = |c: &[(f64, Skill)], length: f64, want: f64| {
        let x = fights(c, length).iter().filter(|o| o.uptime[buff::Frozen] > 0.0).count() as f64 / 4000.0;
        assert!((x - want).abs() < 0.035, "Frost Burst after {c:?}: {x} against {want}");
    };
    frozen(&[(0.0, K::FlameArrow)], 1.0, 0.07);
    frozen(&[(0.0, K::FireWall)], 12.0, 0.0);
    // Bittercold Wind's hits come 47.4 ms apart, and each wall can trigger every 0.57 s: twice in 0.95 s.
    let walls = [(0.0, K::FireWall), (0.5, K::ColdStorm), (8.0, K::BittercoldWind)];
    let (with, without) = (play(&m, &walls, 12.0), play(&m, &walls[..2], 12.0));
    for s in [Embers, Frostbite] {
        assert_eq!(with.hits[s] - without.hits[s], 2, "{s:?}");
    }
    let o = play(&m, &walls[..1], 30.0);
    assert_eq!((o.hits[FireWall], o.hits[Embers], o.hits[Dot]), (15, 8, 20));
    // Vitality Evaporation once a second.
    let vitality = |c: &[(f64, Skill)]| play(&m, c, 6.0).hits[Vitality];
    assert_eq!(vitality(&[(0.0, K::FlameArrow), (0.6, K::Blaze)]), 1);
    assert_eq!(vitality(&[(0.0, K::FlameArrow), (1.2, K::FlameArrow)]), 2);
}
/// Costs and gains, with 1,000 MP and 10% off every cost.
#[test]
fn mp_adds_up() {
    let small = |regen: &str| plain(&[("max_mp", "1000.0"), ("mp_cost_reduction", "10.0"), ("mp_regen", regen)]);
    let lowest = |r: &str, length: f64| Sim::new(&small("0.0"), opt(length), 1).run(&rules(r)).min_mp;
    // Fire Wall costs 200. Nothing lands within 0.5 s.
    close(lowest("opener:\nfire_wall\npriority:\nwait if time < 99", 0.5), 820.0, 1e-9);
    // Firestorm costs 250. Flame Arrow gives back its full 100: reductions leave gains alone.
    close(lowest("opener:\nfirestorm\nflame_arrow\nbittercold_wind\npriority:\nwait if time < 99", 0.55), 775.0, 1e-9);
    // From 820, 100 a second makes 860 after 0.4 s. Hellfire's charge follows.
    let r = rules("opener:\nfire_wall\npriority:\nhellfire if mp > 860 and mp_pct > 86");
    let t = Sim::new(&small("100.0"), opt(2.0), 1).run(&r).log[1].0;
    assert!(t > 0.4 && t < 1.6, "{t}");
    // 280 is not enough for both, so the second waits until Shackles lands and Absorb Essence gives 75.
    let m = plain(&[("mp_regen", "0.0"), ("max_mp", "280.0"), ("mp_cost_reduction", "0.0")]);
    let o = Sim::new(&m, opt(3.0), 1).run(&rules("winters_shackles\nbittercold_wind"));
    assert_eq!(o.casts[K::BittercoldWind], 1);
    assert!(o.log[1].0 > 0.2);
    // Specialisations that change a cost. Negative costs give MP.
    for (skill, spec, want) in [
        (K::Firestorm, "[1]", 125.0),
        (K::FlameArrow, "[1]", -120.0),
        (K::Blaze, "[2]", -150.0),
        (K::Wish, "[1]", 90.0),
        (K::Frost, "[1]", -100.0),
    ] {
        close(plain(&[(sorcerer::class().skills[skill].name.as_str(), spec), ("mp_cost_reduction", "0.0")]).skills[skill].mp, want, 1e-9);
    }
    // Wish 3 gives 500 max MP while Wish is up: 1,000, less 90, and 300 from the chain is more than fits without it.
    let over = |spec: &str, when: &str| {
        let m = plain(&[("max_mp", "1000.0"), ("mp_cost_reduction", "10.0"), ("mp_regen", "0.0"), ("wish", spec)]);
        let r = rules(&format!("opener:\nwish\nflame_arrow\nflame_arrow\nflame_arrow\npriority:\nsteel_barrier if mp > 1000 and {when}"));
        Sim::new(&m, opt(40.0), 1).run(&r).casts[K::SteelBarrier] > 0
    };
    assert!(over("[3]", "wish.up") && !over("[3]", "not wish.up") && !over("[4]", "wish.up"));
    // The Benediction Scroll gives 200.
    assert_eq!(plain(&[("benediction_scroll", "true")]).stats.max_mp, 5083.0);
}
#[test]
fn operators() {
    let v = |s: &str| {
        expr(s).unwrap().eval(&|v| match v {
            Var::Time => 5.0,
            Var::Mp => 3.0,
            _ => 0.0,
        })
    };
    for (s, want) in [
        ("time >= 5", 1.0), ("time <= 5", 1.0), ("time < 5", 0.0), ("time > 5", 0.0), ("time != 5", 0.0), ("time != 4", 1.0),
        ("6 / 3", 2.0), ("-mp + 5", 2.0), ("mp - -2", 5.0),
    ] {
        assert_eq!(v(s), want, "{s}");
    }
}
/// Every name reads the right thing: Steel Barrier goes out the moment the condition turns true.
#[test]
fn names_in_conditions() {
    let m = plain(&[("mp_regen", "0.0")]);
    const NEVER: f64 = 99.0;
    for (opener, cond, want, off) in [
        ("wish", "remaining < 30", 10.0, 0.35),
        // Target HP falls from 100% to 0 in these 40 s.
        ("wish", "target_hp < 50", 20.0, 0.35),
        ("wish", "wish.up and wish.remains < 10", 10.05, 0.35),
        ("fire_wall", "fire_wall.up and fire_wall.remains < 5", 15.61, 0.35),
        ("cold_storm", "cold_storm.up and cold_storm.remains < 5", 15.97, 0.35),
        ("fire_wall", "cold_storm.up", NEVER, 0.0),
        ("flame_arrow", "chain == 1 and time > 1", 3.0, 0.35),
        ("flame_arrow", "chain == 2 and chain.remains < 1", 2.0, 0.35),
        ("flame_arrow", "flame_arrow.casts == 1 and time > 1 and flame_arrow.last", 1.0, 0.35),
        // 48.5 s, less 10 from Wish itself.
        ("wish", "wish.cooldown < 30", 8.5, 0.35),
        // 24.25 s after the release, which comes about 1 s in. All charge levels share it.
        ("hellfire", "hellfire_1.cooldown < 20", 5.0, 1.3),
        ("hellfire", "overheated.up and overheated.remains < 5", 3.3, 1.3),
        ("winters_shackles", "winters_shackles.ready", 24.25, 0.35),
        ("wish", "mp_pct > 101 or mp < 0", NEVER, 0.0),
        ("bittercold_wind", "bittercold_wind.casts > 1", NEVER, 0.0),
        ("winters_shackles", "frost_burst.up and time < 0.5", NEVER, 0.0),
    ] {
        let r = rules(&format!("opener:\n{opener}\npriority:\nsteel_barrier if {cond}"));
        let o = Sim::new(&m, Options { end_hp: 0.0, ..opt(40.0) }, 1).run(&r);
        let t = o.log.iter().find(|x| x.1 == K::SteelBarrier).map_or(NEVER, |x| x.0);
        assert!((t - want).abs() <= off, "{opener}, {cond}: {t} against {want}");
    }
}
#[test]
fn specialisations_and_items() {
    // Tooltip cooldowns without any reduction.
    let cooldown = |k: &str, v: &str, s: Skill| plain(&[(k, v), ("cooldown_reduction", "0.0")]).cooldown[s];
    assert_eq!(cooldown("winters_shackles", "[5]", K::WintersShackles), 30.0);
    assert_eq!(cooldown("frost", "[2]", K::Frost), 25.0);
    assert_eq!(cooldown("hellfire", "[5]", K::HellfireOne), 30.0);
    assert_eq!(cooldown("hellfire", "[4]", K::HellfireTwo), 45.0);
    let gain = |skill: Skill, s: Src, without: &str, with: &str| {
        let x = |spec: &str| hit(&play(&plain(&[(sorcerer::class().skills[skill].name.as_str(), spec)]), &[(0.0, skill)], 2.0), s);
        x(with) / x(without)
    };
    close(gain(K::BittercoldWind, Bittercold, "[4, 2]", "[1]"), 1.25, 1e-9);
    close(gain(K::IceChain, IceChain, "[1, 2]", "[3]"), 1.12, 1e-9);
    // Five hits of 1.15, 1.30 ... 1.75 times.
    close(gain(K::Firestorm, Firestorm, "[4]", "[4, 5]"), 1.45, 1e-9);
    // Every stat and item helps.
    let c = [(0.0, K::FlameArrow), (1.0, K::Hellfire), (2.0, K::BittercoldWind), (3.0, K::Blaze), (4.0, K::Wish), (5.0, K::Pyroclasm)];
    let damage = |k: &str, v: &str| play(&plain(&[(k, v)]), &c, 12.0).damage;
    let usual = play(&plain(&[]), &c, 12.0).damage;
    for (k, less) in [
        ("critical_hit", "400.0"), ("crit_damage_boost", "10.0"), ("double", "20.0"), ("perfect", "10.0"), ("multi_hit", "10.0"), ("attack", "5500.0"),
        ("gear_attack", "3000.0"), ("attack_increase", "30.0"), ("pve_attack", "300.0"), ("front_attack", "0.0"), ("weapon_damage_boost", "20.0"),
        ("damage_boost", "40.0"), ("pve_damage_boost", "70.0"),
    ] {
        assert!(damage(k, less) < usual * 0.9999, "{k}");
    }
    for k in ["roasted_fogus", "holiday_blessing", "battle_enhance_scroll", "power_shard"] {
        assert!(damage(k, "true") > usual * 1.001, "{k}");
    }
    // 10 Critical Hit are 1%, up to 50%. The speed scroll adds its points to 100 + 50.3.
    assert_eq!(plain(&[]).crit_chance(900.0), 0.5);
    assert_eq!(plain(&[("combat_speed_scroll", "15.0")]).base_speed, 165.3);
    assert_eq!(plain(&[("combat_speed_scroll", "5.0")]).base_speed, 155.3);
}
#[test]
fn cooldown_reductions_and_three_second_windows() {
    let m = plain(&[("bittercold_wind", "[5]"), ("winters_shackles", "[4]"), ("ice_chain", "[4]")]);
    // Frost: 24.25 s, less 20 for Bittercold Wind 5.
    let frost = |t: f64| all_ready(&m, &[(0.0, K::Frost), (1.0, K::BittercoldWind), (t, K::Frost)]);
    assert!(frost(4.3) && !frost(4.0));
    // Frost 3 resets Frost Burst.
    assert!(all_ready(&m, &[(0.0, K::FrostBurst), (1.0, K::Frost), (1.2, K::FrostBurst)]));
    // Shackles without 5: 36.4 s, less 1 for each half of Ice Chain 4.
    let shackles = |t: f64| all_ready(&m, &[(0.0, K::WintersShackles), (1.0, K::IceChain), (2.0, K::ColdWave), (t, K::WintersShackles)]);
    assert!(shackles(34.4) && !shackles(34.1));
    // Hellfire without 5: 36.4 s, less 2 for each fireball of Firestorm 4. Wish: 48.5 s, less its own 10 and 3 for Blaze 5.
    let after = |k: &str, v: &str, c: &[(f64, Skill)]| all_ready(&plain(&[(k, v), ("hellfire", "[4]")]), c);
    let c = [(0.0, K::Hellfire), (1.0, K::Firestorm), (27.0, K::Hellfire)];
    assert!(after("firestorm", "[4]", &c) && !after("firestorm", "[5]", &c));
    let c = [(0.0, K::Wish), (1.0, K::Blaze), (36.0, K::Wish)];
    assert!(after("blaze", "[5]", &c) && !after("blaze", "[3]", &c));
    // The next step of a chain can be cast for 3 s, and so can Winter's Illusion after Shackles.
    let second = |first: &str, then: &str| {
        let r = rules(&format!("opener:\n{first}\npriority:\nwait if time < 2.8\n{then}"));
        Sim::new(&m, opt(12.0), 1).run(&r).log[1].1
    };
    assert_eq!(second("flame_arrow", "flame_arrow_chain"), K::Burst);
    assert_eq!(second("ice_chain", "ice_chain"), K::ColdWave);
    assert_eq!(second("winters_shackles", "winters_illusion"), K::WintersIllusion);
}
/// Gaps and flight times are those of timing.toml, measured at 175.33% speed. This build has 150.3%.
#[test]
fn timing() {
    let m = plain(&[]);
    let r = rules("opener:\nwish\nhellfire\npriority:\nwait if time < 99");
    let t: Vec<f64> = (0..4000).map(|i| Sim::new(&m, opt(4.0), i).run(&r).log[1].0).collect();
    let mean = t.iter().sum::<f64>() / 4000.0;
    // 0.31 s after Wish, then 1.5 s of charge with Hellfire 1 and Wish's 10 points of speed.
    let gap = 0.31 * 175.33 / 150.3;
    close(mean, gap + 1.5 / 1.3 * 100.0 / 160.3, 0.002);
    let sd = (t.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 4000.0).sqrt();
    close(sd, gap * 0.05, 0.05);
    let m = plain(&[("hellfire", "[4]"), ("firestorm", "[2]"), ("ice_chain", "[2]")]);
    let after = |a: Skill| m.gap[a][K::Blaze];
    close(m.skills[K::Hellfire].charge, 1.5, 1e-9);
    close(after(K::Firestorm), 0.35 / 1.2, 1e-9);
    close(m.delay("firestorm_first", 1.0).unwrap(), 0.54 / 1.2, 1e-9);
    close(after(K::IceChain), 0.54 / 1.2, 1e-9);
    close(m.delay("ice_chain", 1.0).unwrap(), 0.54 / 1.2, 1e-9);
    close(m.delay("cold_wave", 1.0).unwrap(), 0.21 / 1.2, 1e-9);
}
#[test]
fn an_opener_gives_up_after_ten_seconds() {
    // Blaze needs a Fire Mark, which nothing here gives.
    let r = rules("opener:\nblaze\nwish\npriority:\nwait if time < 99");
    let o = Sim::new(&plain(&[]), opt(15.0), 1).run(&r);
    assert_eq!(o.warnings.len(), 1);
    assert!(o.log[0].0 > 9.9 && o.log[0].0 < 10.2, "{}", o.log[0].0);
}
#[test]
fn ready_counts_everything_that_stops_a_cast() {
    // Blaze needs a Fire Mark, and this build has no Bombardment.
    let r = rules("steel_barrier if blaze.ready or assault_bombardment.ready");
    assert!(Sim::new(&plain(&[]), opt(3.0), 1).run(&r).log.is_empty());
}
/// The whole simulator on frozen files, 20 fights each. Numbers before the 2026-12-23 patch. Recorded when every
/// skill got its own ratio and number per level, which moved damage by at most 0.5% and no cast.
/// A change here must be one you meant to make; then replace the numbers with those the test prints.
#[test]
fn whole_fights() {
    let usual = opt(60.0);
    let mut got = String::from("\n");
    for (character, r, o) in [
        ("reference_short_fight", "short_fight", Options { from_hit: true, ..usual }),
        ("reference_short_fight", "fixed_list", Options { from_hit: true, ..usual }),
        ("reference_multihit_hellfire", "double_hellfire_guide", Options { length: 200.0, end_hp: 0.0, ..usual }),
        ("reference_multihit_hellfire", "double_hellfire_guide", Options { luck: true, dummy: true, ..usual }),
        ("rare", "rare", Options { length: 120.0, ..usual }),
        ("starved", "starved", Options { length: 120.0, ..usual }),
    ] {
        let (m, r) = (load(character), rotation(r));
        let (mut damage, mut buffs, mut idle, mut mp) = (0.0, 0.0, 0.0, 0.0);
        for seed in 0..20 {
            let x = Sim::new(&m, o, seed).run(&r);
            damage += x.damage;
            buffs += x.uptime.iter().sum::<f64>();
            idle += x.idle;
            mp += x.min_mp;
        }
        got += &format!("damage {damage:.0}, buff seconds {buffs:.3}, idle {idle:.2} s, lowest MP {mp:.1}\n");
    }
    let want = "
damage 1237001782, buff seconds 9883.520, idle 0.00 s, lowest MP 94183.4
damage 1078696328, buff seconds 8590.655, idle 192.37 s, lowest MP 94405.5
damage 3333601224, buff seconds 27828.939, idle 0.00 s, lowest MP 89822.2
damage 1029808516, buff seconds 8458.784, idle 0.00 s, lowest MP 91178.1
damage 1459093520, buff seconds 14055.927, idle 0.00 s, lowest MP 92722.7
damage 861679217, buff seconds 14692.362, idle 373.00 s, lowest MP 8.2
";
    assert_eq!(got, want, "got:{got}");
}
