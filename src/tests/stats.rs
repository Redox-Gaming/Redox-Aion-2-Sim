//! Stats that some players have and others do not: each one alone, worked out by hand. Without them nothing may change.
use super::{close, fixture, opt, play, BARE};
use crate::classes::sorcerer::{skill as K, src};
use crate::compare::Settings;
use crate::config::{Character, Model, Target};
use crate::engine::{Options, Outcome, Sim};
use crate::library::Library;

/// The build without consumables, with these lines added to its stats and this target.
fn with(stats: &str, target: &str) -> Result<Model, String> {
    let text = fixture(&format!("{BARE}.toml")).replace("[stats]\n", &format!("[stats]\n{stats}\n"));
    // Tables come last, or they would swallow what follows.
    let (species, stats): (Vec<&str>, Vec<&str>) = text.lines().partition(|l| l.starts_with("species."));
    let species: String = species.iter().map(|l| format!("[stats.species.{}\n", l.strip_prefix("species.").unwrap().replacen(' ', "]\n", 1).replace(", ", "\n"))).collect();
    Model::new(&Character::parse(&format!("{}\n{species}{target}", stats.join("\n")))?, &super::DATA)
}
fn hit(m: &Model, k: crate::class::Skill, s: crate::class::Src, front: f64, back: f64) -> (f64, f64) {
    let o = Sim::new(m, Options { front, back, ..opt(1.0) }, 1).replay(&[(0.0, k)]);
    (o.neutral[s] / o.hits[s] as f64, o.by[s] / o.hits[s] as f64)
}
/// Attack of this build from the side, before the target takes something off: 5605 on the screen, 32% more from gear, 324 against monsters.
const SIDE: f64 = 3276.0 * 0.32 * 1.369 + 5605.0 + 324.0;
/// A Flame Arrow with this Attack and nothing up.
fn arrow(attack: f64) -> f64 {
    (0.63 * attack + 848.0) * 2.255
}
fn flame(m: &Model, front: f64, back: f64) -> f64 {
    hit(m, K::FlameArrow, src::FlameArrow, front, back).0
}
#[test]
fn sides() {
    let m = with("back_attack = 100\nfront_damage_boost = 5\nback_damage_boost = 8", "").unwrap();
    close(flame(&m, 1.0, 0.0), arrow(SIDE + 34.0 - 175.0) * 1.05, 1e-9);
    close(flame(&m, 0.0, 1.0), arrow(SIDE + 100.0 - 175.0) * 1.08, 1e-9);
    close(flame(&m, 0.0, 0.0), arrow(SIDE - 175.0), 1e-9);
    // What is summoned has no sides.
    let wind = |front, back| hit(&m, K::BittercoldWind, src::Bittercold, front, back).0;
    assert_eq!(wind(1.0, 0.0), wind(0.0, 1.0));
    // Critical Hit from one side: 300 is 30% on top of 10%.
    let c = with("back_critical_hit = 300\nfront_critical_hit = 100", "").unwrap();
    let c = Model { critical_hit: 100.0, ..c };
    let crit = |front, back| {
        let (neutral, all) = hit(&c, K::FlameArrow, src::FlameArrow, front, back);
        all / neutral
    };
    close(crit(0.0, 1.0) / crit(0.0, 0.0), (1.0 + 0.4 * 0.677) / (1.0 + 0.1 * 0.677), 1e-9);
    close(crit(1.0, 0.0) / crit(0.0, 0.0), (1.0 + 0.2 * 0.677) / (1.0 + 0.1 * 0.677), 1e-9);
}
#[test]
fn a_target_that_turns_gives_every_side_its_share() {
    let m = with("back_attack = 1000\nfront_damage_boost = 20", "").unwrap();
    let casts: Vec<_> = (0..100).map(|i| (i as f64 * 0.997, K::FlameArrow)).collect();
    let all = |front, back, seed| Sim::new(&m, Options { front, back, ..opt(100.0) }, seed).replay(&casts).neutral[src::FlameArrow];
    let mean = |front, back| (0..400).map(|i| all(front, back, i)).sum::<f64>() / 400.0;
    let want = 0.58 * all(1.0, 0.0, 1) + 0.27 * all(0.0, 1.0, 1) + 0.15 * all(0.0, 0.0, 1);
    close(mean(0.58, 0.27), want, 0.002);
    assert_eq!(all(0.58, 0.27, 7), all(0.58, 0.27, 7));
    assert!(Settings { front: 60.0, back: 50.0, ..Default::default() }.check().unwrap_err().contains("front and back together"));
}
#[test]
fn elements() {
    let (none, m) = (with("", "").unwrap(), with("fire_boost = 12\nwater_boost = 7\nearth_boost = 50", "").unwrap());
    let gain = |k, s| hit(&m, k, s, 1.0, 0.0).0 / hit(&none, k, s, 1.0, 0.0).0;
    close(gain(K::FlameArrow, src::FlameArrow), 1.12, 1e-9);
    close(gain(K::IceChain, src::IceChain), 1.07, 1e-9);
    // One pile with Element Enhancement's 30%: 142, not 130 x 1.12.
    let after = |m: &Model| {
        let o: Outcome = play(m, &[(0.0, K::ElementEnhancement), (1.0, K::FlameArrow)], 2.0);
        o.neutral[src::FlameArrow]
    };
    close(after(&m) / after(&none), 1.42 / 1.30, 1e-9);
}
#[test]
fn species() {
    let stats = "species.undead attack = 200, damage_boost = 10";
    let dummy = with(stats, "").unwrap();
    close(flame(&dummy, 1.0, 0.0), arrow(SIDE + 34.0 - 175.0), 1e-9);
    let m = with(stats, "[target]\nspecies = \"undead\"").unwrap();
    close(flame(&m, 1.0, 0.0), arrow(SIDE + 200.0 + 34.0 - 175.0) * 2.355 / 2.255, 1e-9);
    assert!(with(stats, "[target]\nspecies = \"beast\"").unwrap().notes[0].contains("nothing for beast"));
}
#[test]
fn defense_and_penetration() {
    let boss = |stats: &str, target: &str| with(stats, &format!("[target]\nboss = true\n{target}"));
    // (10600 - 1600) / 10 = 900 off the hit, and no Attack lost to the dummy's defense. The boss stats of this build count.
    let known = |lost: f64| ((0.63 * (SIDE + 34.0 + 122.0) + 848.0 - lost) * 2.345, 1e-9);
    let m = boss("penetration = 1600", "raw_defense = 10600").unwrap();
    close(flame(&m, 1.0, 0.0), known(900.0).0, 1e-9);
    assert_eq!(flame(&m, 1.0, 0.0), flame(&boss("", "defense = 900").unwrap(), 1.0, 0.0));
    // More Penetration than it has defense gives nothing extra.
    for raw in ["1000", "0"] {
        close(flame(&boss("penetration = 1600", &format!("raw_defense = {raw}")).unwrap(), 1.0, 0.0), known(0.0).0, 1e-9);
    }
    let m = boss("", "raw_defense = 10600").unwrap();
    close(flame(&m, 1.0, 0.0), known(1060.0).0, 1e-9);
    assert!(m.notes.iter().any(|x| x.contains("penetration is not given")), "{:?}", m.notes);
    assert!(boss("", "raw_defense = 10600\ndefense = 900").err().unwrap().contains("give one"));
}
#[test]
fn a_named_enemy_is_the_measured_one() {
    let ludra: Target = Library::built_in().target("ludra").unwrap();
    let mut c = Character::parse(&fixture(&format!("{BARE}.toml")).replace("[stats]\n", "[stats]\npenetration = 1600\n")).unwrap();
    c.target = ludra;
    let named = Model::new(&c, &super::DATA).unwrap();
    let by_hand = with("", "[target]\nboss = true\ndefense = 900\ndamage_tolerance = 100\ncrit_damage_tolerance = 9.5\ndouble_resist = 7").unwrap();
    let casts = [(0.0, K::Wish), (0.3, K::FlameArrow), (0.8, K::Hellfire), (1.5, K::Firestorm), (2.0, K::BittercoldWind)];
    assert_eq!(play(&named, &casts, 5.0).damage, play(&by_hand, &casts, 5.0).damage);
    assert!(named.notes[0].contains("Eternal Ludra") && named.notes[0].contains("measured by one player"), "{:?}", named.notes);
    assert!(Library::built_in().target("ludro").err().unwrap().contains("use one of ludra"));
}
#[test]
fn a_perfect_is_your_highest_roll_and_more() {
    let m = with("min_attack = 948\nmax_attack = 1121", "").unwrap();
    // The upper half of the rolls, raised like the rest of your gear.
    let (attack, more) = (SIDE - 175.0, 86.5 * 1.32 * 1.369);
    close(m.perfect_damage[src::FlameArrow], 1.05 * arrow(attack + more) / arrow(attack), 1e-9);
    // The number of the skill level is not rolled, so it counts for less where that number is a bigger part of the hit.
    assert!(m.perfect_damage[src::Vitality] < m.perfect_damage[src::Pyroclasm]);
    // A weapon that always rolls the same leaves the 1.05, and without the two numbers it is the measured average.
    close(with("min_attack = 1000\nmax_attack = 1000", "").unwrap().perfect_damage[src::FlameArrow], 1.05, 1e-9);
    assert_eq!(with("", "").unwrap().perfect_damage[src::FlameArrow], 1.057);
    // The average hit stays as it is; only Perfects change.
    let (a, b) = (hit(&m, K::FlameArrow, src::FlameArrow, 1.0, 0.0), hit(&with("", "").unwrap(), K::FlameArrow, src::FlameArrow, 1.0, 0.0));
    let chance = m.perfect / 100.0;
    assert_eq!(a.0, b.0);
    close(a.1 / b.1, (1.0 + chance * (m.perfect_damage[src::FlameArrow] - 1.0)) / (1.0 + chance * 0.057), 1e-9);
    assert!(with("min_attack = 948", "").err().unwrap().contains("belong together"));
    assert!(with("min_attack = 1121\nmax_attack = 948", "").err().unwrap().contains("more than max_attack"));
}
#[test]
fn the_dummy_has_defense() {
    let data = Library::built_in().data("sorcerer").unwrap();
    let with = |stats: &str, target: &str| {
        let text = fixture(&format!("{BARE}.toml")).replace("[stats]\n", &format!("[stats]\n{stats}\n"));
        Model::new(&Character::parse(&format!("{text}\n{target}")).unwrap(), &data).unwrap()
    };
    let (full, less) = (with("penetration = 1700", ""), with("penetration = 700", ""));
    // 1,400 less 700 is 70 off a hit, before your boosts and Flame Arrow's 5% in PvE.
    close(flame(&full, 1.0, 0.0) - flame(&less, 1.0, 0.0), 70.0 * 1.05 * 2.255, 1e-6);
    // Penetration above its Defense does nothing, and whoever does not give it loses nothing.
    assert_eq!(flame(&full, 1.0, 0.0), flame(&with("penetration = 1400", ""), 1.0, 0.0));
    assert_eq!(flame(&full, 1.0, 0.0), flame(&with("", ""), 1.0, 0.0));
    // A target with a Defense of its own has only that one.
    let boss = "[target]\nboss = true\nraw_defense = 700";
    assert_eq!(flame(&with("penetration = 1700", boss), 1.0, 0.0), flame(&with("penetration = 700", boss), 1.0, 0.0));
}
