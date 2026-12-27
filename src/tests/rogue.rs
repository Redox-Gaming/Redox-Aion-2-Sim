//! Stacks, several uses, and what crits, sides and the target's HP set off, with a made-up class that has all of them.
use super::classes::hit;
use super::{close, parse_with, sorcerer};
use crate::class::Class;
use crate::config::{Character, GameData, Model};
use crate::engine::{Options, Outcome, Sim};

const ROGUE: &str = r#"
name = "rogue"
label = "Rogue"
passives = ["finisher", "sneak", "echo"]
[[skills]]
name = "stab"
label = "stab"
steps = [
  { land = "stab", after = "blow" },
  { give = "insignia", after = "blow", lasts = 15 },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "burst"
label = "burst"
steps = [
  { land = "burst", after = "blow", down = "insignia" },
  { land = "burst", after = "blow", share = 2, up = "insignia", most = 2 },
  { land = "burst", after = "blow", share = 3, up = "insignia", stacks = 3 },
  { end = "insignia" },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "sting"
label = "sting"
during = "insignia"
stacks = 2
steps = [
  { land = "sting", after = "blow" },
  { spend = "insignia", by = 2 },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "ambush"
label = "ambush"
uses = 2
steps = [
  { land = "ambush", after = "blow" },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, uses_add = 2 },
]
[[skills]]
name = "gore"
label = "gore"
opened = true
steps = [
  { land = "gore", after = "blow" },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "fury"
label = "fury"
steps = [
  { give = "fury", after = "now", lasts = 20 },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "reset"
label = "reset"
steps = [
  { reset = "ambush" },
]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[sources]]
name = "stab"
label = "stab"
element = "physical"
kind = "own"
skill = "stab" 
[[sources]]
name = "burst"
label = "burst"
element = "physical"
kind = "own"
skill = "burst" 
[[sources]]
name = "sting"
label = "sting"
element = "physical"
kind = "own"
skill = "sting" 
[[sources]]
name = "ambush"
label = "ambush"
element = "physical"
kind = "own"
skill = "ambush" 
[[sources]]
name = "gore"
label = "gore"
element = "physical"
kind = "own"
skill = "gore" 
[[sources]]
name = "finisher"
label = "finisher"
element = "physical"
kind = "triggered"
passive = "finisher"
[[sources]]
name = "sneak"
label = "sneak"
element = "physical"
kind = "triggered"
passive = "sneak"
[[sources]]
name = "echo"
label = "echo"
element = "physical"
kind = "triggered"
passive = "echo"
[[buffs]]
name = "insignia"
label = "Insignia"
stacks = 5
[[buffs]]
name = "fury"
label = "Fury"
stacks = 3
[[buffs]]
name = "count"
label = "Count"
stacks = 4
[[procs]]
name = "light_gore"
on_crit = true
from = ["stab"]
then = [{ open = "gore", lasts = 5, uses = 3 }]
[[procs]]
name = "finisher"
level = 1
of = "finisher"
target_hp_below = 30
every = "finisher.interval"
then = [{ land = "finisher" }]
[[procs]]
name = "sneak"
level = 1
of = "sneak"
side = "back"
from = ["ambush"]
then = [{ land = "sneak" }]
[[procs]]
name = "count"
level = 1
of = "echo"
from = ["stab"]
then = [{ give = "count", lasts = 999 }]
[[procs]]
name = "every_fourth"
during = ["count"]
stacks = 4
from = ["stab"]
then = [{ end = "count" }, { land = "echo" }]
[[mods]]
only = ["ambush"]
side = "back"
hit_times = 1.3
[[mods]]
during = "fury"
per_stack = true
attack = 10
crit_damage = 20
multi_hit = 5
[[mods]]
during = "fury"
side = "back"
side_boost = 25
[[mods]]
only = ["sting"]
target_hp_below = 50
taken = 100
"#;
/// No numbers per level, so a skill does its ratio times 825, which is what the dummy leaves of 1000 Attack.
fn rogue(level: i64, crit: f64, specs: &str) -> Model {
    let skill = |name: &str, ratio: f64, cooldown: f64| format!("[skills.{name}]\nratio = {ratio:?}\nlevels = {:?}\ncooldown = {cooldown:?}\n", vec![0.0; 40]);
    let passive = |name: &str, ratio: f64| format!("[procs.{name}]\nratio = {ratio:?}\nlevels = {:?}\ninterval = 0.9\n", vec![0.0; 40]);
    let numbers = [
        skill("stab", 100.0, 0.0),
        skill("burst", 200.0, 5.0),
        skill("sting", 400.0, 0.0),
        skill("ambush", 300.0, 10.0),
        skill("gore", 100.0, 0.0),
        skill("fury", 0.0, 0.0),
        skill("reset", 0.0, 1000.0),
        passive("finisher", 50.0),
        passive("sneak", 60.0),
        passive("echo", 70.0),
    ]
    .concat();
    let names = ["stab", "burst", "sting", "ambush", "gore", "fury", "reset"];
    let gaps: String = names.iter().map(|x| format!("[gap.{x}]\ndefault = 1.0\n")).collect();
    let timing = format!("reference_speed = 100.0\njitter = 0.0\n{gaps}[delay]\nblow = 0.2\nnow = 0.01\n");
    let class = Box::leak(Box::new(Class::parse(ROGUE).unwrap_or_else(|e| panic!("{e}"))));
    let data = GameData::parse(class, &super::fixture("data/game.toml"), &numbers, &timing).unwrap_or_else(|e| panic!("{e}"));
    let stats = format!("critical_hit = {crit:?}\ncrit_damage_boost = 0\ndouble = 0\nperfect = 0\nmulti_hit = 0\ncooldown_reduction = 0\ncombat_speed = 0\nattack = 1000\ngear_attack = 0
attack_increase = 0\npve_attack = 0\nfront_attack = 0\nweapon_damage_boost = 0\npower_shard_damage_boost = 0\ndamage_boost = 0\npve_damage_boost = 0\nmax_mp = 1000\nmp_regen = 0\nmp_cost_reduction = 0");
    let levels: String = names.iter().map(|x| format!("{x} = 20\n")).collect();
    let text = format!("name = \"Rogue\"\nclass = \"rogue\"\n[stats]\n{stats}\n[levels]\n{levels}finisher = {level}\nsneak = {level}\necho = {level}\n[stigmas]\n[specs]\n{specs}");
    Model::new(&Character::parse(&text).unwrap(), &data).unwrap_or_else(|e| panic!("{e}"))
}
fn opt(length: f64) -> Options {
    super::opt(length)
}
fn fight(m: &Model, o: Options, list: &str) -> Outcome {
    Sim::new(m, o, 1).run(&parse_with(m.class, list).unwrap_or_else(|e| panic!("{e}")))
}
fn script(m: &Model, length: f64, list: &str) -> Outcome {
    fight(m, opt(length), &format!("opener:\n{list}\npriority:\nwait if time < 999"))
}
fn casts(m: &Model, o: &Outcome, name: &str) -> u32 {
    o.casts[m.class.skill(name).unwrap()]
}
fn times(m: &Model, o: &Outcome, name: &str) -> Vec<f64> {
    let k = m.class.skill(name).unwrap();
    o.log.iter().filter(|x| x.1 == k).map(|x| x.0.round()).collect()
}

#[test]
fn stacks_build_up_and_are_spent() {
    let m = rogue(0, 0.0, "");
    // 2 x 825 without a stack, twice that with one or two, three times with three or more.
    for (stabs, share) in [(0, 1.0), (1, 2.0), (2, 2.0), (3, 3.0), (7, 3.0)] {
        let o = script(&m, 20.0, &format!("{}burst", "stab\n".repeat(stabs)));
        assert_eq!(hit(&m, &o, "burst"), (1650.0 * share, 1), "{stabs}");
    }
    // Burst ends them all, so the second one finds none.
    let o = script(&m, 20.0, "stab\nstab\nstab\nburst\nburst");
    assert_eq!(hit(&m, &o, "burst"), (1650.0 * 4.0 / 2.0, 2));
    // Sting needs two and takes two: five are the most there are, so seven Stabs pay for two Stings.
    let o = script(&m, 30.0, &format!("{}sting\nsting\nsting", "stab\n".repeat(7)));
    assert_eq!((casts(&m, &o, "sting"), o.warnings.len()), (2, 1), "{:?}", o.warnings);
    // They last 15 s from the newest: with 16 s without a Stab they are gone.
    let o = fight(&m, opt(30.0), "stab if time < 3\nburst if time > 18.5");
    assert_eq!(hit(&m, &o, "burst").0, 1650.0);
    // Rotations can ask how many there are.
    let o = fight(&m, opt(60.0), "sting if insignia.stacks == 4\nstab");
    assert_eq!(o.log.iter().take(5).filter(|x| x.1 == m.class.skill("stab").unwrap()).count(), 4);
    assert_eq!(o.log[4].1, m.class.skill("sting").unwrap());
}
#[test]
fn skills_with_several_uses() {
    let m = rogue(0, 0.0, "");
    // Two at once, then one for every 10 s.
    assert_eq!(times(&m, &fight(&m, opt(35.0), "ambush"), "ambush"), [0.0, 1.0, 10.0, 20.0, 30.0]);
    let four = rogue(0, 0.0, "ambush = [5]");
    assert_eq!(times(&four, &fight(&four, opt(25.0), "ambush"), "ambush"), [0.0, 1.0, 2.0, 3.0, 10.0, 20.0]);
    // Uses come back while one waits, but never more than there is room for.
    assert_eq!(times(&m, &fight(&m, opt(60.0), "ambush if time > 45"), "ambush"), [45.0, 46.0, 55.0]);
    // A reset gives all of them back.
    assert_eq!(times(&m, &script(&m, 9.0, "ambush\nambush\nreset\nambush\nambush"), "ambush"), [0.0, 1.0, 3.0, 4.0]);
    // Rotations can ask how many are left: keeping one back means one every 10 s from the start.
    assert_eq!(times(&m, &fight(&m, opt(35.0), "ambush if ambush.uses > 1"), "ambush"), [0.0, 10.0, 20.0, 30.0]);
}
#[test]
fn crits_light_a_skill() {
    // Never without crits. With luck averaged out they still have to happen now and then.
    let never = rogue(0, 0.0, "");
    assert_eq!(casts(&never, &fight(&never, opt(60.0), "gore\nstab"), "gore"), 0);
    let m = rogue(0, 300.0, "");
    // A crit (30% of Stabs) opens three Gores in a row, or fewer if another crit would come first; here only Stab crits count.
    let mut share = [0.0, 0.0];
    let mut damage = [0.0, 0.0];
    for (i, luck) in [false, true].into_iter().enumerate() {
        for seed in 0..2000 {
            let o = Sim::new(&m, Options { luck, ..opt(100.0) }, seed).run(&parse_with(m.class, "gore\nstab").unwrap());
            share[i] += casts(&m, &o, "gore") as f64 / casts(&m, &o, "stab") as f64 / 2000.0;
            damage[i] += o.damage / 2000.0;
        }
    }
    close(share[0], 0.9, 0.02);
    close(share[0], share[1], 0.02);
    close(damage[0], damage[1], 0.01);
    // Three casts, not four, and not after 5 s.
    let sure = Model { critical_hit: 500.0, ..rogue(0, 0.0, "") };
    let mut lit = 0;
    for seed in 0..50 {
        let o = Sim::new(&sure, opt(9.0), seed).run(&parse_with(sure.class, "opener:\nstab\npriority:\ngore if gore.uses > 0").unwrap());
        assert!([0, 3].contains(&casts(&sure, &o, "gore")));
        lit += casts(&sure, &o, "gore") / 3;
        let late = Sim::new(&sure, opt(9.0), seed).run(&parse_with(sure.class, "opener:\nstab\npriority:\ngore if time > 6").unwrap());
        assert_eq!(casts(&sure, &late, "gore"), 0);
    }
    assert!((12..38).contains(&lit), "{lit}");
}
#[test]
fn sides_the_targets_hp_and_every_fourth_hit() {
    let m = rogue(1, 0.0, "");
    let at = |front, back, list: &str| fight(&m, Options { front, back, ..opt(5.0) }, &format!("opener:\n{list}\npriority:\nwait if time < 99"));
    // From behind Ambush does 1.3 times its damage and sets something off.
    let (front, back) = (at(1.0, 0.0, "ambush"), at(0.0, 1.0, "ambush"));
    assert_eq!((hit(&m, &front, "ambush").0, hit(&m, &front, "sneak").1), (2475.0, 0));
    assert_eq!((hit(&m, &back, "ambush").0, hit(&m, &back, "sneak")), (3217.5, (495.0, 1)));
    // The target's HP falls evenly, so it is below 30% in the last 30 of 100 s, and below 50% in the second half.
    let o = fight(&m, Options { end_hp: 0.0, ..opt(100.0) }, "stab");
    let (stab, last) = (hit(&m, &o, "stab").1, hit(&m, &o, "finisher"));
    assert!(last.0 == 412.5 && (29..=30).contains(&last.1) && stab == 100, "{last:?} {stab}");
    assert_eq!(hit(&m, &o, "echo"), (577.5, 25));
    let sting = |time: &str| hit(&m, &fight(&m, Options { end_hp: 0.0, ..opt(100.0) }, &format!("sting if time {time}\nstab if insignia.stacks < 2")), "sting").0;
    assert_eq!((sting("< 45"), sting("> 55")), (3300.0, 6600.0));
}
#[test]
fn a_buff_can_count_for_each_stack() {
    let m = rogue(0, 200.0, "");
    let run = |furies: usize, front, back| {
        let o = fight(&m, Options { front, back, ..opt(9.0) }, &format!("opener:\n{}stab\npriority:\nwait if time < 99", "fury\n".repeat(furies)));
        let s = m.class.sources.ids().next().unwrap();
        (o.neutral[s], o.by[s] / o.neutral[s])
    };
    // Each gives 100 of 1000 Attack, 20 points of crit damage and 5 of Multi-Hit, three times at most.
    let again = |p: f64| {
        let (e, a): (f64, f64) = (1.05, 0.75);
        1.0 + p * ((1.0 - a) * (e + a * e * e + a * a * e.powi(3)) + a.powi(3) * e.powi(4) - 1.0)
    };
    for (furies, stacks) in [(0, 0.0), (1, 1.0), (2, 2.0), (3, 3.0), (5, 3.0)] {
        let (neutral, luck) = run(furies, 1.0, 0.0);
        close(neutral, 825.0 + 100.0 * stacks, 1e-9);
        close(luck, (1.0 + 0.2 * (0.5 + 0.2 * stacks)) * again(0.2 + 0.05 * stacks), 1e-9);
    }
    // From behind it raises the boost for that side as well.
    close(run(1, 0.0, 1.0).0, 925.0 * 1.25, 1e-9);
}
#[test]
fn mistakes_with_stacks() {
    for (from, to, says) in [
        ("stacks = 2\nsteps", "stacks = 6\nsteps", "skill sting: asks for more stacks"),
        ("up = \"insignia\", stacks = 3", "up = \"insignia\", stacks = 9", "skill burst: asks for more stacks"),
        ("during = [\"count\"]\nstacks = 4", "during = [\"count\"]\nstacks = 5", "proc every_fourth: asks for more stacks"),
        ("during = \"fury\"\nper_stack", "per_stack", "[[mods]] number 2: per_stack needs a buff"),
        ("down = \"insignia\" }", "down = \"insignia\", stacks = 1 }", "`stacks` means nothing here"),
        ("spend = \"insignia\", by = 2", "spend = \"insignia\"", "needs `by`"),
        ("uses = 2\n", "uses = 0\n", "skill ambush: uses = 0"),
        ("side = \"back\"\nfrom", "side = \"behind\"\nfrom", "behind"),
        ("then = [{ open = \"gore\", lasts = 5, uses = 3 }]", "then = [{ end = \"count\" }]", "skill gore: `opened` goes with a step"),
    ] {
        assert!(ROGUE.contains(from), "{from}");
        let e = Class::parse(&ROGUE.replacen(from, to, 1)).err().unwrap_or_else(|| panic!("accepted: {to}"));
        assert!(e.contains(says), "{to}: {e}");
    }
    assert!(parse_with(sorcerer::class(), "blaze if wish.stacks").err().unwrap().contains("`wish.stacks < 3`"));
}
