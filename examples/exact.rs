//! Plays random characters with random rotations and prints every result to the last digit, for `tools/golden.py`.
//!
//!   cargo run --release --example exact -- [-n characters] [--only number]
//!
//! No real character is in here on purpose: every stat, level, specialisation, stigma, consumable and target is drawn at random,
//! so a change shows whoever it concerns. Everything goes in as the text of the files a player writes and comes out by name.
//! Fails if a skill, damage source, buff, specialisation or level was never used, so nothing new can stay untested.
use aion2_sim::class::{Class, Skill};
use aion2_sim::config::{Character, GameData, Model};
use aion2_sim::engine::{Options, Outcome, Rng, Sim};
use aion2_sim::library::Library;
use aion2_sim::rotation;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Refused by the simulator: not built yet.
const REFUSED: [(&str, u8); 2] = [("frost_burst", 5), ("ice_chain", 5)];
/// The numbers of now and of before the patch.
const DATA: [(&str, &str, &str, &str); 2] = [
    ("now", include_str!("../data/game.toml"), include_str!("../data/sorcerer/skills.toml"), include_str!("../data/sorcerer/timing.toml")),
    (
        "before",
        include_str!("../tests/fixtures/data/game.toml"),
        include_str!("../tests/fixtures/data/sorcerer/skills.toml"),
        include_str!("../tests/fixtures/data/sorcerer/timing.toml"),
    ),
];

/// Its own stream, so the draws do not depend on the simulator's.
struct Dice(Rng);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        (self.0.f() * n as f64) as usize
    }
    fn yes(&mut self, chance: f64) -> bool {
        self.0.f() < chance
    }
    /// With one decimal, as a stat screen shows it. Often exactly 0, which plenty of real characters have.
    fn stat(&mut self, max: f64) -> f64 {
        if self.yes(0.1) {
            0.0
        } else {
            (self.0.f() * max * 10.0).round() / 10.0
        }
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

#[derive(Default)]
struct Seen {
    casts: BTreeSet<&'static str>,
    sources: BTreeSet<&'static str>,
    buffs: BTreeSet<&'static str>,
    specs: BTreeSet<(&'static str, u8)>,
    levels: BTreeSet<(&'static str, i64)>,
}

/// A character file. With the names in it that can be cast.
fn character(class: &'static Class, i: usize, d: &mut Dice, dummy: bool, seen: &mut Seen) -> (String, Vec<&'static str>) {
    let mut t = format!("name = \"random {i}\"\n[stats]\n");
    let gear = 200.0 + d.stat(6000.0);
    let increase = d.stat(80.0);
    let attack = ((gear + d.stat(2000.0)) * (1.0 + increase / 100.0) + 1.0).ceil();
    let _ = write!(t, "attack = {attack:?}\ngear_attack = {gear:?}\nattack_increase = {increase:?}\nmax_mp = {:?}\n", 600.0 + d.stat(8000.0));
    for (name, max) in [
        ("critical_hit", 2500.0), ("crit_damage_boost", 60.0), ("double", 50.0), ("perfect", 50.0), ("multi_hit", 60.0), ("cooldown_reduction", 40.0),
        ("combat_speed", 100.0), ("pve_attack", 700.0), ("front_attack", 200.0), ("weapon_damage_boost", 60.0), ("power_shard_damage_boost", 300.0),
        ("damage_boost", 100.0), ("pve_damage_boost", 150.0), ("mp_regen", 300.0), ("mp_cost_reduction", 40.0), ("boss_attack", 300.0), ("boss_damage_boost", 40.0),
    ] {
        let _ = writeln!(t, "{name} = {:?}", d.stat(max));
    }
    // Stats that many characters do not have, and files may leave out.
    for (name, max) in [
        ("penetration", 4000.0), ("back_attack", 200.0), ("front_damage_boost", 20.0), ("back_damage_boost", 20.0), ("front_critical_hit", 300.0),
        ("back_critical_hit", 300.0), ("fire_boost", 30.0), ("water_boost", 30.0), ("earth_boost", 30.0), ("wind_boost", 30.0),
    ] {
        if d.yes(0.5) {
            let _ = writeln!(t, "{name} = {:?}", d.stat(max));
        }
    }
    // Dice of their own, so that everything drawn after them stayed the same when they were added.
    let mut own = Dice(Rng::new(9_000_000 + i as u64));
    if own.yes(0.5) {
        let min = own.stat(1200.0);
        let _ = writeln!(t, "min_attack = {min:?}\nmax_attack = {:?}", min + own.stat(400.0));
    }
    if d.yes(0.5) {
        let _ = writeln!(t, "[stats.species.undead]\nattack = {:?}\ndamage_boost = {:?}", d.stat(300.0), d.stat(30.0));
    }
    t += "[consumables]\n";
    let _ = writeln!(t, "combat_speed_scroll = {:?}", [0.0, 10.0, 15.0][d.below(3)]);
    let _ = writeln!(t, "power_shard = {}", ["0", "5", "10", "true", "false"][d.below(5)]);
    for name in ["battle_enhance_scroll", "benediction_scroll", "roasted_fogus", "holiday_blessing"] {
        let _ = writeln!(t, "{name} = {}", d.yes(0.5));
    }
    if !dummy && d.yes(0.6) {
        t += "[target]\nboss = true\n";
        if d.yes(0.5) {
            let _ = writeln!(t, "species = \"{}\"", ["undead", "beast"][d.below(2)]);
        }
        let raw = d.yes(0.5);
        if raw {
            let _ = writeln!(t, "raw_defense = {:?}", d.stat(20000.0));
        }
        for (name, max) in [
            ("double_resist", 30.0), ("multi_hit_resist", 30.0), ("perfect_resist", 30.0), ("crit_resist", 1500.0),
            ("defense", 2500.0), ("damage_tolerance", 120.0), ("crit_damage_tolerance", 40.0),
        ] {
            if !raw || name != "defense" {
                let _ = writeln!(t, "{name} = {:?}", d.stat(max));
            }
        }
    }
    let mut cast = vec![];
    let mut specs = String::new();
    t += "[levels]\n";
    for s in class.own_level() {
        let name = class.skills[s].name.as_str();
        // Level 0 is a skill not learned yet.
        let level = if d.yes(0.03) { 0 } else { 1 + d.below(40) as i64 };
        let _ = writeln!(t, "{name} = {level}");
        if level == 0 {
            continue;
        }
        seen.levels.insert((name, level));
        cast.push(name);
        let mut open: Vec<u8> = (1..=5u8).filter(|n| level >= [8, 8, 8, 12, 16][*n as usize - 1] && !REFUSED.contains(&(name, *n))).collect();
        d.shuffle(&mut open);
        open.truncate(d.below(1 + [8, 12, 20].iter().filter(|x| level >= **x).count() * 2).min([8, 12, 20].iter().filter(|x| level >= **x).count()));
        open.sort();
        seen.specs.extend(open.iter().map(|n| (name, *n)));
        if name == "winters_shackles" && open.contains(&4) {
            cast.push("winters_illusion");
        }
        let _ = writeln!(specs, "{name} = {open:?}");
    }
    for name in class.passives.iter().map(String::as_str) {
        let level = if d.yes(0.1) { 0 } else { 1 + d.below(40) as i64 };
        let _ = writeln!(t, "{name} = {level}");
        seen.levels.insert((name, level));
    }
    t += "[stigmas]\n";
    let mut all: Vec<_> = class.stigmas().collect();
    d.shuffle(&mut all);
    for s in &all[..d.below(7)] {
        let name = class.skills[*s].name.as_str();
        let level = 1 + d.below(25) as i64;
        let _ = writeln!(t, "{name} = {level}");
        seen.levels.insert((name, level));
        cast.push(name);
    }
    (t + "[specs]\n" + &specs, cast)
}

/// A rotation file: everything the character has, in any order, some of it under a condition.
fn rules(class: &Class, d: &mut Dice, cast: &[&'static str]) -> String {
    let buffs = class.buffs.iter().map(|b| b.name.as_str()).collect::<Vec<_>>();
    let mut list = cast.to_vec();
    if list.contains(&"hellfire") {
        // The partly charged ones share its button, so one of the three per fight.
        let one = ["hellfire", "hellfire", "hellfire_1", "hellfire_2"][d.below(4)];
        list.iter_mut().filter(|x| **x == "hellfire").for_each(|x| *x = one);
    }
    d.shuffle(&mut list);
    let mut t = String::new();
    if d.yes(0.5) {
        t += "opener:\n";
        for x in &list[..d.below(list.len().min(7) + 1)] {
            let _ = writeln!(t, "{x}");
        }
        d.shuffle(&mut list);
    }
    t += "priority:\n";
    for x in list.iter().filter(|x| **x != "flame_arrow") {
        let _ = write!(t, "{x}");
        if d.yes(0.35) {
            let (buff, other) = (buffs[d.below(buffs.len())], cast[d.below(cast.len())]);
            let _ = match d.below(12) {
                0 => write!(t, " if {buff}.up"),
                1 => write!(t, " if not {buff}.up"),
                2 => write!(t, " if {buff}.remains < {}", 1 + d.below(8)),
                3 => write!(t, " if {other}.cooldown > {}", 1 + d.below(20)),
                4 => write!(t, " if {other}.ready or time < 20"),
                5 => write!(t, " if mp_pct > {}", d.below(80)),
                6 => write!(t, " if mp - 300 > {}", d.below(1500)),
                7 => write!(t, " if remaining > {}", d.below(60)),
                8 => write!(t, " if target_hp > {} or time > 60", d.below(90)),
                9 => write!(t, " if chain != {} and chain.remains < 2.5", 1 + d.below(3)),
                10 => write!(t, " if {other}.casts > {} or time > 70", d.below(4)),
                _ => write!(t, " if not {other}.last"),
            };
        }
        t.push('\n');
    }
    if cast.contains(&"flame_arrow") {
        t += "flame_arrow_chain\n";
    }
    if d.yes(0.1) {
        t += "wait if mp_pct < 5\n";
    }
    t
}

/// Every skill at a fixed time, whether it is ready or not and whether the build has it or not.
fn casts(class: &Class) -> Vec<(f64, Skill)> {
    let mut t = 0.0;
    let mut v = vec![];
    for round in 0..2 {
        for s in class.skills.ids() {
            v.push((t, s));
            t += if round == 0 { 1.1 } else { 0.37 };
        }
    }
    v
}

fn print(c: &'static Class, name: &str, o: &Outcome, seen: &mut Seen) {
    println!("{name} damage {:?} min_mp {:?} idle {:?}", o.damage, o.min_mp, o.idle);
    for k in c.sources.ids() {
        let label = c.sources[k].label.as_str();
        if o.hits[k] > 0 {
            seen.sources.insert(label);
            println!("  {label}: {:?} {:?} {}", o.by[k], o.neutral[k], o.hits[k]);
        }
    }
    let mut casts = String::new();
    for s in c.skills.ids().filter(|s| o.casts[*s] > 0) {
        let name = c.skills[s].name.as_str();
        seen.casts.insert(name);
        let _ = write!(casts, " {name} {}", o.casts[s]);
    }
    println!("  casts{casts}");
    for b in c.buffs.ids().filter(|b| o.uptime[*b] > 0.0) {
        let name = c.buffs[b].name.as_str();
        seen.buffs.insert(name);
        print!("  {name} {:?}", o.uptime[b]);
    }
    println!();
    // When each cast happened, in one number.
    let when = o.log.iter().fold(0u64, |h, (t, _, used)| (h ^ t.to_bits() ^ used.is_some() as u64).wrapping_mul(0x100000001B3).rotate_left(17));
    println!("  times {when:016x} warnings {}", o.warnings.len());
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let value = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].parse::<usize>().expect("a number"));
    let (n, only) = (value("-n").unwrap_or(1500), value("--only"));
    let class = Library::built_in().class("sorcerer").unwrap();
    let data: Vec<(&str, GameData)> = DATA.iter().map(|(name, g, s, t)| (*name, GameData::parse(class, g, s, t).unwrap())).collect();
    let fixed = casts(class);
    let mut seen = Seen::default();
    for i in 0..n {
        let mut d = Dice(Rng::new(7_000_000 + i as u64));
        let dummy = d.yes(0.2);
        let (sheet, cast) = character(class, i, &mut d, dummy, &mut seen);
        if cast.is_empty() {
            continue;
        }
        let list = rules(class, &mut d, &cast);
        // Mostly today's numbers.
        let (which, numbers) = &data[[0, 0, 0, 1][d.below(4)]];
        // Half of them stand in front, as most files assume; for the rest the target turns.
        let front = if d.yes(0.5) { 1.0 } else { d.stat(1.0) };
        let o = Options {
            length: 40.0 + d.stat(140.0),
            luck: d.yes(0.4),
            end_hp: if dummy || d.yes(0.4) { 100.0 } else { d.stat(100.0) },
            record: true,
            dummy,
            from_hit: d.yes(0.3),
            close: d.yes(0.3),
            front,
            back: (1.0 - front) * d.stat(1.0),
            late: 0.0,
        };
        if only.is_some_and(|x| x != i) {
            continue;
        }
        if only.is_some() {
            println!("{sheet}\n{list}");
        }
        let c = Character::parse(&sheet).unwrap_or_else(|e| panic!("{i}: {e}\n{sheet}"));
        let m = Model::new(&c, numbers).unwrap_or_else(|e| panic!("{i}: {e}\n{sheet}"));
        let r = rotation::parse(class, "random", &list).unwrap_or_else(|e| panic!("{i}: {e}\n{list}"));
        print(class, &format!("{i} {which} rules"), &Sim::new(&m, o, i as u64).run(&r), &mut seen);
        print(class, &format!("{i} {which} fixed"), &Sim::new(&m, o, i as u64).replay(&fixed), &mut seen);
        println!("  notes {}", m.notes.len());
    }
    if only.is_some() {
        return;
    }
    let mut missing: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut miss = |what, x: String| missing.entry(what).or_default().push(x);
    class.skills.iter().filter(|s| !seen.casts.contains(s.name.as_str())).for_each(|s| miss("skills", s.name.clone()));
    class.sources.iter().filter(|s| !seen.sources.contains(s.label.as_str())).for_each(|s| miss("sources", s.label.clone()));
    class.buffs.iter().filter(|b| !seen.buffs.contains(b.name.as_str())).for_each(|b| miss("buffs", b.name.clone()));
    let names = |v: Vec<Skill>| v.into_iter().map(|s| class.skills[s].name.as_str()).collect::<Vec<_>>();
    let (own, stigmas) = (names(class.own_level().collect()), names(class.stigmas().collect()));
    for name in &own {
        (1..=5).filter(|x| !REFUSED.contains(&(*name, *x)) && !seen.specs.contains(&(*name, *x))).for_each(|x| miss("specialisations", format!("{name} {x}")));
    }
    let with_40 = own.into_iter().chain(class.passives.iter().map(String::as_str)).map(|x| (x, 40));
    for (name, top) in with_40.chain(stigmas.into_iter().map(|x| (x, 25))) {
        (1..=top).filter(|l| !seen.levels.contains(&(name, *l))).for_each(|l| miss("levels", format!("{name} {l}")));
    }
    if !missing.is_empty() {
        eprintln!("never used: {missing:?}");
        std::process::exit(1);
    }
    println!("{n} characters; every skill, source, buff, specialisation and level was used");
}
