//! How a fight plays out: its clock, its end, the opener, burns and hit delays.
use super::{parse, close, load, opt, play, with, BARE, FULL};
use crate::config::{GameData, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::class::{Skill, Src};
use crate::classes::sorcerer::{self, buff, skill as K, src};

fn run(text: &str, o: Options) -> Outcome {
    Sim::new(&load(FULL), o, 1).run(&parse("t", text).unwrap())
}
/// When a skill was first cast.
fn when(o: &Outcome, s: Skill) -> f64 {
    o.log.iter().find(|x| x.1 == s).unwrap_or_else(|| panic!("no {s:?}")).0
}

#[test]
fn the_clock_starts_at_the_first_damage() {
    let from_hit = |length| Options { from_hit: true, ..opt(length) };
    let steel = |cond: &str, o| {
        let o = run(&format!("opener:\nelement_enhancement\nhellfire\npriority:\nsteel_barrier if {cond}"), o);
        // Hellfire's first hit lands 0.19 s after the release.
        (when(&o, K::SteelBarrier) - when(&o, K::Hellfire) - 0.19, o)
    };
    let o = steel("time > 2", from_hit(10.0)).1;
    // Up before the clock starts and for 20 s: all of the 10 s, not more.
    close(o.uptime[buff::ElementEnhancement], 10.0, 1e-9);
    // Also when it was refreshed on the way.
    let o = Sim::new(&load(FULL), from_hit(10.0), 1).replay(&[(0.0, K::Wish), (1.0, K::Wish), (2.0, K::Hellfire)]);
    close(o.uptime[buff::Wish], 10.0, 1e-9);
    // Conditions count from there, to within the 0.01 s between two looks at the list.
    for (cond, want) in [("time > 2", 2.0), ("remaining < 7", 3.0), ("target_hp < 50", 5.0)] {
        let x = steel(cond, Options { end_hp: 0.0, ..from_hit(10.0) }).0;
        assert!((x - want).abs() < 0.03, "{cond}: {x} against {want}");
    }
    // Before that the whole fight remains.
    assert!(steel("remaining != 10", from_hit(10.0)).0 > 0.0);
    // Without damage it starts 3 s after you could first cast, and the fight still lasts 10 s.
    let o = run("steel_barrier if time > 1", from_hit(10.0));
    assert!((when(&o, K::SteelBarrier) - 4.0).abs() < 0.03);
    let o = run("steel_barrier if remaining < 0.5", from_hit(10.0));
    assert!((when(&o, K::SteelBarrier) - 12.5).abs() < 0.03);
}
#[test]
fn nothing_counts_after_the_end() {
    // Hellfire charges for 0.7 s at this speed and is still at it when the fight ends. By then
    // Delayed Explosion's hit at 4.41 s is due, or not.
    let r = |wait: f64| format!("opener:\ndelayed_explosion\npriority:\nwait if time < {wait}\nhellfire");
    let hits = |length: f64| {
        let o = run(&r(length - 0.2), opt(length));
        assert_eq!((o.casts[K::Hellfire], o.log.len()), (0, 1));
        o.hits.iter().sum::<u32>()
    };
    assert_eq!((hits(4.3), hits(4.5)), (0, 1));
    // The same when the first hit starts the clock during the charge, and so ends the fight sooner:
    // Bittercold Wind's hits come 0.0474 s apart, 7 of them within 0.3 s.
    let o = run("opener:\nbittercold_wind\npriority:\nhellfire", Options { from_hit: true, ..opt(0.3) });
    assert_eq!((o.casts[K::Hellfire], o.hits[src::Bittercold]), (0, 7));
}
#[test]
fn an_opener_skips_at_once_what_waiting_cannot_help() {
    // This build has neither Assault Bombardment nor Winter's Shackles 4, and Wish costs 100 MP.
    let first = |m: &[(&str, &str)], opener: &str| {
        let r = parse("t", &format!("opener:\n{opener}\nsteel_barrier\npriority:\nwait if time < 99")).unwrap();
        let o = Sim::new(&with(FULL, m).unwrap(), opt(30.0), 1).run(&r);
        (when(&o, K::SteelBarrier), o.warnings.join("; "))
    };
    for (m, opener, why) in [
        (&[][..], "assault_bombardment", "does not have it"),
        (&[], "winters_shackles\nwinters_illusion", "does not have it"),
        (&[("max_mp", "50.0"), ("mp_cost_reduction", "0.0"), ("benediction_scroll", "false"), ("wish", "[4]")], "wish", "max MP"),
        (&[], "flame_arrow\npyroclasm", "not cast in the 3 s"),
        (&[], "cold_wave", "not cast in the 3 s"),
        (&[("winters_shackles", "[4]")], "winters_illusion", "not cast in the 3 s"),
    ] {
        let (t, warning) = first(m, opener);
        assert!(t < 1.0 && warning.contains(why), "{opener}: {t}, {warning}");
    }
    // The chain stays open for 3 s. Wish is still ready then, but Burst is not due any more.
    let (t, warning) = first(&[], "fire_wall\nflame_arrow\nfire_wall\nburst");
    assert!(t > 10.0 && warning.contains("fire_wall, not usable for 10 s; opener skipped burst: "), "{t}, {warning}");
    // A real cooldown is waited for: Firestorm's 5 s less 19.1%.
    let (t, warning) = first(&[], "firestorm\nfirestorm");
    assert!(t > 4.0 && t < 5.0 && warning.is_empty(), "{t}, {warning}");
}
/// Damage of the ticks at these casts, one by one.
fn ticks(m: &Model, c: &[(f64, Skill)], s: Src) -> Vec<f64> {
    // Lengths half way between ticks: what one more second adds is one tick.
    let total = |end: u32| play(m, c, end as f64 + 0.5).neutral[s];
    (0..40).map(|i| total(i + 1) - total(i)).filter(|x| *x > 1.0).collect()
}
#[test]
fn burns_lock_buffs_and_ignore_the_debuff() {
    // Measured on the training dummy: none of 675 ticks under Delayed Explosion's debuff was 1.25 times as big,
    // and more than 3,500 ticks stayed the same while Wish or Element Enhancement came or went.
    let m = with(BARE, &[("hellfire", "[2, 4, 5]")]).unwrap();
    for (skill, s, count) in [(K::FireWall, src::Dot, 20), (K::ColdStorm, src::Dot, 20), (K::Hellfire, src::HellfireBurn, 10)] {
        let plain = ticks(&m, &[(0.0, skill)], s);
        assert_eq!(plain.len(), count);
        for later in [K::DelayedExplosion, K::Wish, K::ElementEnhancement] {
            let x = ticks(&m, &[(0.0, skill), (0.5, later)], s);
            assert_eq!(x.len(), count);
            x.iter().for_each(|one| close(*one, plain[0], 1e-6));
        }
        // Up at the cast, over before the last tick: Wish lasts 20 s.
        let x = ticks(&m, &[(0.0, K::Wish), (12.0, skill)], s);
        assert_eq!(x.len(), count);
        x.iter().for_each(|one| close(*one, x[0], 1e-6));
        assert!(x[0] > 1.1 * plain[0]);
    }
    // A wall reads your buffs 0.2 s after the cast, for its hits and for its ticks.
    let wish = |t: f64| ticks(&m, &[(0.0, K::FireWall), (t, K::Wish)], src::Dot)[0];
    assert!(wish(0.1) > 1.1 * wish(0.2));
}
#[test]
fn a_new_wall_replaces_the_old_ticks() {
    // The debuffs come 0.61 and 0.97 s after the cast, so the ticks up to then are the old wall's.
    let m = load(BARE);
    let count = |c: &[(f64, Skill)]| play(&m, c, 50.0).hits[src::Dot];
    assert_eq!(count(&[(0.0, K::FireWall), (10.1, K::FireWall)]), 10 + 20);
    assert_eq!(count(&[(0.0, K::ColdStorm), (10.1, K::ColdStorm)]), 10 + 20);
    // Fire Wall and Cold Storm leave each other's alone.
    assert_eq!(count(&[(0.0, K::FireWall), (1.0, K::ColdStorm)]), 40);
}
/// When a cast at 0 s first lands: the shortest fight in which it does.
fn lands(m: &Model, before: &[(f64, Skill)], cast: (f64, Skill), s: Src) -> f64 {
    let c = [before, &[cast]].concat();
    (0..6000).map(|i| i as f64 / 1000.0).find(|end| play(m, &c, *end).hits[s] > 0).unwrap_or_else(|| panic!("{s:?} never lands")) - cast.0
}
#[test]
fn speed_shortens_only_the_cast_in_a_delay() {
    // Measured on the training dummy, Pyroclasm, Winter's Illusion and Glacial Smite assumed. At 175.33% speed, and of that the cast.
    let known = [
        (K::FlameArrow, src::FlameArrow, 0.50, 0.27),
        (K::Burst, src::Burst, 0.45, 0.24),
        (K::Pyroclasm, src::Pyroclasm, 0.34, 0.20),
        (K::Firestorm, src::Firestorm, 0.54, 0.30),
        (K::BittercoldWind, src::Bittercold, 0.51, 0.34),
        (K::FireWall, src::FireWall, 0.61, 0.57),
        (K::ColdStorm, src::ColdStorm, 0.88, 0.52),
        (K::Blaze, src::Blaze, 0.10, 0.10),
        (K::DelayedExplosion, src::DelayedExplosion, 4.41, 0.28),
        (K::WintersShackles, src::Shackles, 0.24, 0.22),
        (K::WintersIllusion, src::WintersIllusion, 0.23, 0.20),
        (K::IceChain, src::IceChain, 0.54, 0.54),
        (K::GlacialSmite, src::GlacialSmite, 0.34, 0.30),
        (K::Hellfire, src::Hellfire, 0.19, 0.0),
        (K::ColdWave, src::ColdWave, 0.21, 0.0),
        (K::AssaultBombardment, src::Bombardment, 0.48, 0.0),
        (K::FrostBurst, src::FrostBurst, 0.23, 0.0),
    ];
    let at = |speed: &str| with(BARE, &[("combat_speed", speed), ("ice_chain", "[4]"), ("firestorm", "[4]")]).unwrap();
    let (usual, slow) = (at("75.33"), at("50.0"));
    for (skill, s, delay, cast) in known {
        for (m, want) in [(&usual, delay), (&slow, delay + cast * (175.33 / 150.0 - 1.0))] {
            let t = lands(m, &[], (0.0, skill), s);
            assert!((t - want).abs() < 0.0021, "{s:?}: {t} against {want}");
        }
    }
    // The rest, which are not hits: Wish 4 gives 10 points, so 160% here.
    let at = |name: &str, slower: f64| slow.delay(name, slower).unwrap();
    let more = |cast: f64| cast * (175.33 / 160.0 - 1.0);
    for (name, cast) in [
        ("pyroclasm_boost", 0.20),
        ("blaze_delayed", 0.10),
        ("cold_storm_debuff", 0.60),
        ("delayed_debuff", 0.28),
        ("delayed_debuff_end", 0.28),
        ("fragments", 0.20),
        ("hellfire_second", 0.0),
        ("firestorm_step", 0.0),
        ("bittercold_step", 0.0),
        ("fire_wall_step", 0.0),
        ("assault_buff", 0.0),
        ("self_buff", 0.0),
        ("overheated", 0.0),
    ] {
        assert!((at(name, 175.33 / 160.0) - at(name, 1.0) - more(cast)).abs() < 1e-9, "{name}");
    }
    // Your speed at the press counts, not at the landing. Wish 4 gives it 0.05 s after its cast.
    let wish = |before: f64| lands(&slow, &[(0.0, K::Wish)], (before, K::Firestorm), src::Firestorm);
    assert!((wish(0.02) - 0.54 - 0.30 * (175.33 / 150.0 - 1.0)).abs() < 0.0021);
    assert!((wish(1.0) - 0.54 - 0.30 * (175.33 / 160.0 - 1.0)).abs() < 0.0021);
    // Specialisations that give 20% skill speed shorten all of it.
    let fast = with(BARE, &[("combat_speed", "50.0"), ("ice_chain", "[2]"), ("firestorm", "[2]")]).unwrap();
    for (skill, s) in [(K::Firestorm, src::Firestorm), (K::IceChain, src::IceChain)] {
        assert!((lands(&fast, &[], (0.0, skill), s) - lands(&slow, &[], (0.0, skill), s) / 1.2).abs() < 0.0021);
    }
}
#[test]
fn a_cast_part_is_part_of_its_delay() {
    let read = |a: &str, b: &str| {
        let timing = super::fixture("data/sorcerer/timing.toml");
        assert!(timing.contains(a));
        GameData::parse(sorcerer::class(), &super::fixture("data/game.toml"), &super::fixture("data/sorcerer/skills.toml"), &timing.replace(a, b)).err().unwrap_or_default()
    };
    assert_eq!(read("glacial_smite = 0.30", "glacial_smite = 0.33"), "");
    assert!(read("glacial_smite = 0.30", "glacial_smite = 0.35").contains("[cast_part] glacial_smite = 0.35: must be between 0 and 0.34"));
    assert!(read("glacial_smite = 0.30", "glacial_smit = 0.30").contains("glacial_smit"));
}
#[test]
fn next_to_the_target_nothing_has_to_fly() {
    // Measured on the training dummy at 175.33% speed, at range and next to the dummy: medians of 0.497 and 0.285 s
    // for Flame Arrow, 0.448 and 0.249 for Burst, 0.544 and 0.300 for Firestorm. Bittercold Wind took 0.50 at both.
    let m = with(BARE, &[("combat_speed", "75.33"), ("firestorm", "[4]")]).unwrap();
    let first = |m: &Model, close: bool, skill: Skill, s: Src| {
        let hit = |end: f64| Sim::new(m, Options { close, ..opt(end) }, 1).replay(&[(0.0, skill)]).hits[s] > 0;
        (0..2000).map(|i| i as f64 / 1000.0).find(|end| hit(*end)).unwrap()
    };
    for (skill, s, flight) in [
        (K::FlameArrow, src::FlameArrow, 0.22),
        (K::Burst, src::Burst, 0.20),
        (K::Firestorm, src::Firestorm, 0.24),
        (K::BittercoldWind, src::Bittercold, 0.0),
        (K::Hellfire, src::Hellfire, 0.0),
    ] {
        let saved = first(&m, false, skill, s) - first(&m, true, skill, s);
        assert!((saved - flight).abs() < 0.0021, "{s:?}: {saved}");
    }
    // Specialisation 2 shortens the whole flight: 0.24 s becomes 0.20.
    let fast = with(BARE, &[("combat_speed", "75.33"), ("firestorm", "[2]")]).unwrap();
    let saved = first(&fast, false, K::Firestorm, src::Firestorm) - first(&fast, true, K::Firestorm, src::Firestorm);
    assert!((saved - 0.20).abs() < 0.0021, "{saved}");
    // At range unless asked for.
    assert!(!crate::compare::Settings::default().close);
}
#[test]
fn an_explosion_ignores_another_ones_debuff() {
    // The first explosion comes at 4.41 s, 0.07 s after its own debuff ended, but during the second one's.
    let m = load(BARE);
    let hit = |c: &[(f64, Skill)]| play(&m, c, 5.0).neutral[src::DelayedExplosion];
    close(hit(&[(0.0, K::DelayedExplosion), (2.0, K::DelayedExplosion)]), hit(&[(0.0, K::DelayedExplosion)]), 1e-9);
}
/// A fight in which `by hand` lines come this late.
fn hands(text: &str, late: f64, length: f64, seed: u64) -> Outcome {
    Sim::new(&load(FULL), Options { late, ..opt(length) }, seed).run(&parse("t", text).unwrap())
}
/// Damage, every cast and its time, to the last digit.
fn all(o: &Outcome) -> (f64, f64, Vec<(f64, Skill, Option<crate::class::Buff>)>) {
    (o.damage, o.idle, o.log.clone())
}
#[test]
fn late_changes_nothing_without_marks_and_marks_nothing_without_late() {
    let guide = super::fixture("double_hellfire_guide.txt");
    let mut marked = String::new();
    let mut in_list = false;
    for l in guide.lines().map(|l| l.split('#').next().unwrap().trim()).filter(|l| !l.is_empty()) {
        let (head, rest) = l.split_once(' ').unwrap_or((l, ""));
        marked += &if in_list { format!("{head} by hand {rest}\n") } else { format!("{l}\n") };
        in_list |= l == "priority:";
    }
    assert!(!parse("t", &guide).unwrap().by_hand() && parse("t", &marked).unwrap().by_hand());
    for seed in 0..5 {
        let usual = all(&hands(&guide, 0.0, 100.0, seed));
        assert_eq!(usual, all(&hands(&guide, 0.4, 100.0, seed)));
        assert_eq!(usual, all(&hands(&marked, 0.0, 100.0, seed)));
        assert_ne!(usual, all(&hands(&marked, 0.4, 100.0, seed)));
    }
}
#[test]
fn a_press_by_hand_comes_late_by_about_that_much() {
    // Steel Barrier can be cast from 2 s on, and nothing else is in the way.
    let late = |by: f64| (0..400).map(|seed| when(&hands("steel_barrier by hand if time > 2", by, 5.0, seed), K::SteelBarrier) - 2.0).collect::<Vec<_>>();
    let v = late(0.4);
    // From half to one and a half times 0.4 s, and up to 0.02 s until the list is looked at again.
    assert!(v.iter().all(|x| (0.199..0.63).contains(x)), "{v:?}");
    assert!(v.iter().any(|x| *x < 0.28) && v.iter().any(|x| *x > 0.54));
    assert!((v.iter().sum::<f64>() / 400.0 - 0.41).abs() < 0.015);
    // The same seed has the same hands.
    assert_eq!(v, late(0.4));
    // A chance that is gone before the press is missed, and the next one takes its time again.
    let o = hands("steel_barrier by hand if (time > 1 and time < 1.15) or time > 2", 0.4, 5.0, 1);
    assert!(when(&o, K::SteelBarrier) > 2.19);
    // While a `wait` holds nobody is about to press.
    let o = hands("wait if time < 2\nsteel_barrier by hand", 0.4, 5.0, 1);
    assert!(when(&o, K::SteelBarrier) > 2.19);
}
#[test]
fn the_macro_fills_the_gap_until_a_late_press() {
    let list = |mark: &str| format!("hellfire{mark} if time > 1\nflame_arrow_chain");
    let (sharp, late) = (hands(&list(" by hand"), 0.0, 20.0, 1), hands(&list(" by hand"), 1.0, 20.0, 1));
    let before = |o: &Outcome| o.log.iter().take_while(|x| x.1 != K::Hellfire).count();
    // The chain goes on during the second that Hellfire comes later, and there is never nothing to cast.
    assert!(when(&late, K::Hellfire) > when(&sharp, K::Hellfire) + 0.4);
    assert!(before(&late) > before(&sharp), "{} {}", before(&late), before(&sharp));
    assert_eq!((sharp.idle, late.idle), (0.0, 0.0));
    // Alone in the list there is nothing to fill it with.
    assert!(hands("steel_barrier by hand", 0.4, 0.39, 1).idle > 0.19);
}
#[test]
fn what_lights_up_during_a_charge_is_pressed_right_after_it() {
    // Hellfire charges from 0 s on. Steel Barrier can be pressed from 0.1 s on, so 0.3 s later the charge still runs.
    let o = hands("opener:\nhellfire\npriority:\nsteel_barrier by hand if time > 0.1\nflame_arrow_chain", 0.2, 3.0, 1);
    assert!(when(&o, K::Hellfire) > 0.4, "{}", when(&o, K::Hellfire));
    assert_eq!(o.log[1].1, K::SteelBarrier);
}
