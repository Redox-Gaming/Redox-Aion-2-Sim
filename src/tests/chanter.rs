//! The Chanter: what it brought to the engine, against hand calculations and four logged pulls on the dummy.
use super::classes::hit;
use super::{close, fixture, opt, parse_with};
use crate::config::{Character, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::library::Library;

/// This character with parts of its file replaced.
fn chanter(changes: &[(&str, &str)]) -> Model {
    // Without Earth's Promise, whose boost starts with the first hit.
    let mut text = fixture("chanter.toml").replace("earths_promise = 15", "earths_promise = 0");
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    Model::new(&Character::parse(&text).unwrap(), &Library::built_in().data("chanter").unwrap()).unwrap()
}
fn side(length: f64) -> Options {
    Options { front: 0.0, ..opt(length) }
}
fn replay(m: &Model, casts: &[(f64, &str)], length: f64) -> Outcome {
    let casts: Vec<_> = casts.iter().map(|(t, s)| (*t, m.class.skill(s).unwrap())).collect();
    Sim::new(m, side(length), 1).replay(&casts)
}
fn fight(m: &Model, list: &str, length: f64) -> Outcome {
    Sim::new(m, side(length), 1).run(&parse_with(m.class, list).unwrap())
}
/// Hits per cast are listed one by one, so this is a single one of them.
fn one(m: &Model, casts: &[(f64, &str)], source: &str) -> f64 {
    let (x, n) = hit(m, &replay(m, casts, 4.0), source);
    assert!(n > 0, "{source} never hit");
    x
}
/// A cast with this tooltip: Weapon Damage Boost and Attack increase as given. The dummy takes 275 Attack.
fn damage(ratio: f64, number: f64, weapon: f64, increase: f64, boost: f64) -> f64 {
    let rest = 2131.0 / 1.0908 - 1551.0;
    (((1551.0 * (1.1159 + weapon) + rest) * (1.0908 + increase) + 268.0 - 275.0) * ratio + number) * (1.0 + 0.0889 + 0.4426 + boost)
}
#[test]
fn hits_are_as_in_the_tooltip() {
    let m = chanter(&[]);
    // The number counts for the whole cast, split over its hits. Bursting Blow is one hit, whatever its page says.
    for (skill, ratio, number, hits) in [
        ("onslaught", 0.8421, 1880.0, 2.0),
        ("resonance_crush", 0.9818, 5460.0, 5.0),
        ("storm_chain", 2.9411, 3223.0, 1.0),
        ("incandescent_blow", 2.5222 * 1.12, 5830.0 * 1.12, 2.0),
        ("bursting_blow", 2.8079 * 1.12, 3242.0 * 1.12, 1.0),
        ("spinning_strike", 8.4715 * 1.2, 11436.0 * 1.2, 1.0),
    ] {
        let (x, n) = hit(&m, &replay(&m, &[(0.0, skill)], 4.0), skill);
        assert_eq!(f64::from(n), hits, "{skill}");
        close(x, damage(ratio, number / hits, 0.0, 0.0, 0.0) / hits, 1e-3);
    }
}
#[test]
fn power_of_the_storm() {
    let m = chanter(&[]);
    let storm = m.class.skill("power_of_the_storm").unwrap();
    // 120 s, 30 less from level 5, and 11% off. Its own cooldown starts before it helps (LOG: 80.1 s).
    close(m.cooldown[storm], 80.1, 1e-9);
    assert_eq!(fight(&m, "power_of_the_storm", 79.0).casts[storm], 1);
    assert_eq!(fight(&m, "power_of_the_storm", 81.0).casts[storm], 2);
    // Under it Tempest's Call comes back after 45 s less 31%, not less 11% (LOG: 31.05 s). It counts at the cast, not later.
    let call = m.class.skill("tempests_call").unwrap();
    let gap = |list: &str| {
        let o = fight(&m, list, 60.0);
        let t: Vec<f64> = o.log.iter().filter(|x| x.1 == call).map(|x| x.0).collect();
        t[1] - t[0]
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.02, "{a} is not {b}");
    near(gap("power_of_the_storm\ntempests_call"), 31.05);
    near(gap("tempests_call"), 40.05);
    near(gap("tempests_call\npower_of_the_storm if time > 1"), 40.05);
    // Faster casts, and 20% Attack at level 20.
    let chain = |m: &Model, list: &str| fight(m, list, 15.0).casts[m.class.skill("onslaught").unwrap()];
    assert!(chain(&m, "power_of_the_storm\nonslaught_chain") > chain(&m, "onslaught_chain"));
    let cast = [(0.0, "power_of_the_storm"), (1.0, "bolt_crush")];
    for (level, attack) in [(19, 0.0), (20, 0.2)] {
        let m = chanter(&[("power_of_the_storm = 20", &format!("power_of_the_storm = {level}"))]);
        close(one(&m, &cast, "bolt_crush"), damage(1.348, 1490.0, 0.0, attack, 0.0), 1e-3);
    }
}
#[test]
fn tempests_call() {
    for (level, weapon, attack, perfect) in [(9, 0.0, 0.1, 0.0), (10, 0.0, 0.1, 10.0), (15, 0.1, 0.1, 10.0), (20, 0.1, 0.2, 10.0)] {
        let m = chanter(&[("tempests_call = 20", &format!("tempests_call = {level}"))]);
        let o = replay(&m, &[(0.0, "tempests_call"), (1.0, "bolt_crush")], 3.0);
        close(hit(&m, &o, "bolt_crush").0, damage(1.348, 1490.0, weapon, attack, 0.0), 1e-3);
        // Luck on average: 50% crits of 1.8697, 10.7% Double, Perfect, and Multi-Hit of 26.5%.
        let s = m.class.sources.ids().find(|s| m.class.sources[*s].name == "bolt_crush").unwrap();
        let again: f64 = [0.25, 0.75 * 0.25, 0.5625 * 0.25, 0.421875].iter().zip(1..).map(|(p, n)| p * 1.05f64.powi(n)).sum();
        let luck = 1.43485 * 1.107 * (1.0 + (0.3382 + perfect / 100.0) * 0.057) * (1.0 + 0.265 * (again - 1.0));
        close(o.by[s] / o.neutral[s], luck, 1e-6);
    }
}
#[test]
fn spinning_strike_stacks_crit_damage() {
    let m = chanter(&[]);
    let s = m.class.sources.ids().find(|s| m.class.sources[*s].name == "bolt_crush").unwrap();
    let crit = |spins: &[f64]| {
        let mut casts: Vec<(f64, &str)> = spins.iter().map(|t| (*t, "spinning_strike")).collect();
        casts.push((5.0, "bolt_crush"));
        let o = replay(&m, &casts, 8.0);
        o.by[s] / o.neutral[s]
    };
    for (spins, more) in [(&[0.0][..], 0.15), (&[0.0, 1.0], 0.30), (&[0.0, 1.0, 2.0], 0.30)] {
        close(crit(spins) / crit(&[]), (1.0 + 0.5 * (0.8697 + more)) / (1.0 + 0.5 * 0.8697), 1e-6);
    }
    // Every cast of the left click chain brings it 1 s closer: 26.7 s become about half.
    let count = |specs: &str| {
        let m = chanter(&[("onslaught = [4, 5]", &format!("onslaught = {specs}"))]);
        fight(&m, "spinning_strike\nonslaught_chain", 100.0).casts[m.class.skill("spinning_strike").unwrap()]
    };
    assert_eq!(count("[3, 5]"), 4);
    assert!((9..=11).contains(&count("[4, 5]")), "{}", count("[4, 5]"));
}
/// 5.4 points at level 1 and 0.4 more for each level: 11 at level 15, from the second hit on.
#[test]
fn earths_promise() {
    let m = chanter(&[("earths_promise = 0", "earths_promise = 15")]);
    let after = |m: &Model| one(m, &[(0.0, "onslaught"), (1.0, "storm_chain")], "storm_chain");
    close(after(&m) / after(&chanter(&[])), (1.5315 + 0.11) / 1.5315, 1e-6);
}
/// Storm Chain is a fourth step only with its specialisation; without it the chain starts over.
#[test]
fn a_chain_leaves_out_steps_you_do_not_have() {
    let order = |specs: &str| {
        let m = chanter(&[("onslaught = [4, 5]", &format!("onslaught = {specs}"))]);
        let o = fight(&m, "onslaught_chain", 6.0);
        // Without a stop: a step you do not have would hold up the chain until its 3 s are over.
        assert!(o.log.windows(2).take(6).all(|x| x[1].0 - x[0].0 < 1.0), "{specs}");
        o.log.iter().take(6).map(|x| m.class.skills[x.1].name.clone()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(order("[4, 5]"), "onslaught resonance_crush bolt_crush storm_chain onslaught resonance_crush");
    assert_eq!(order("[3, 4]"), "onslaught resonance_crush bolt_crush onslaught resonance_crush bolt_crush");
}
#[test]
fn less_defense_on_the_target() {
    let stigma = ("obliterate = 5", "fracturing_blow = 5");
    let boss = |raw: f64| format!("[target]\nboss = true\nraw_defense = {raw}\n[levels]");
    let bolt = |m: &Model, broken: bool| one(m, &[(0.0, "fracturing_blow"), (if broken { 1.0 } else { 10.0 }, "bolt_crush")][..], "bolt_crush");
    let both = |target: &str| {
        let m = chanter(&[stigma, ("[levels]", target)]);
        let after = replay(&m, &[(0.0, "fracturing_blow"), (10.0, "bolt_crush")], 12.0);
        (bolt(&m, true), hit(&m, &after, "bolt_crush").0)
    };
    // 11,380 less 1,380 Penetration is 1,000 off a hit; with 30% less Defense it is 658.6. Bosses have boost 1.5665 for you.
    let (broken, whole) = both(&boss(11380.0));
    close(broken - whole, 341.4 * (1.0 + 0.0889 + 0.4426 + 0.035), 1e-3);
    // Below your Penetration there is nothing left to take.
    let (broken, whole) = both(&boss(1000.0));
    close(broken, whole, 1e-9);
    // The dummy has 1,400, so 1,380 Penetration leaves 2 off a hit, and nothing once its Defense is lower.
    let (broken, whole) = both("[levels]");
    close(broken - whole, 2.0 * (1.0 + 0.0889 + 0.4426), 1e-3);
}
/// From level 15 on it makes Wind's Promise 1.5 times as strong; below that it does nothing for damage.
#[test]
fn guardian_blessing_strengthens_winds_promise() {
    let promise = |level: u32| {
        let m = chanter(&[("obliterate = 5", &format!("guardian_blessing = {level}"))]);
        let o = fight(&m, "guardian_blessing\nonslaught_chain", 60.0);
        let s = m.class.sources.ids().find(|s| m.class.sources[*s].name == "winds_promise").unwrap();
        o.neutral[s] / o.hits[s] as f64
    };
    let ratio = promise(15) / promise(14);
    assert!(ratio > 1.45 && ratio < 1.55, "{ratio}");
}
/// 1,260 less 1,031 Accuracy is 22.9% parried, and a parried hit keeps 44%. Never from behind.
#[test]
fn hits_are_parried_from_the_front() {
    let boss = |lines: &str| format!("[target]\nboss = true\n{lines}\n[levels]");
    let storm = |changes: &[(&str, &str)], casts: &[(f64, &str)], front: f64, back: f64| {
        let m = chanter(changes);
        let casts: Vec<_> = casts.iter().map(|(t, s)| (*t, m.class.skill(s).unwrap())).collect();
        let o = Sim::new(&m, Options { front, back, ..opt(6.0) }, 1).replay(&casts);
        let s = |name: &str| m.class.sources.ids().find(|s| m.class.sources[*s].name == name).unwrap();
        (o.by[s("storm_chain")] / o.neutral[s("storm_chain")], o.by[s("rushing_smash")] / o.neutral[s("rushing_smash")])
    };
    let (acc, parry) = (("penetration = ", "accuracy = 1031\npenetration = "), boss("parry = 1260"));
    let target = ("[levels]", parry.as_str());
    let casts = [(1.0, "storm_chain"), (3.0, "rushing_smash")];
    let safe = storm(&[acc, ("[levels]", &boss(""))], &casts, 1.0, 0.0);
    let hit = |changes: &[(&str, &str)], casts: &[(f64, &str)]| storm(changes, casts, 1.0, 0.0);
    let parried = hit(&[acc, target], &casts);
    close(parried.0 / safe.0, 1.0 - 0.229 * 0.56, 1e-9);
    // Rushing Smash 5 ignores Block and Evasion.
    close(parried.1, safe.1, 1e-9);
    let behind = |c: &[(&str, &str)]| storm(c, &casts, 0.0, 1.0).0;
    close(behind(&[acc, target]), behind(&[acc, ("[levels]", &boss(""))]), 1e-9);
    // Without Accuracy in the file nothing is parried, and the player is told.
    close(hit(&[target], &casts).0, safe.0, 1e-9);
    assert!(chanter(&[target]).notes.iter().any(|x| x.contains("stats.accuracy is not given")));
    // Tempest's Call gives 100 (and Perfect), food another 100.
    let called = [(0.0, "tempests_call"), casts[0], casts[1]];
    close(hit(&[acc, target], &called).0 / hit(&[acc, ("[levels]", &boss(""))], &called).0, 1.0 - 0.129 * 0.56, 1e-9);
    close(hit(&[acc, target, ("[target]", "[consumables]\naccuracy_food = true\n[target]")], &casts).0 / safe.0, 1.0 - 0.129 * 0.56, 1e-9);
}
#[test]
fn everything_can_happen() {
    let build = |stigmas: &str| {
        let text = fixture("chanter.toml").replace("rushing_smash = [4, 5]", "rushing_smash = [3, 5]").replace("dark_crush = [3]  ", "dark_crush = [3, 4]  ");
        let (a, b) = (text.find("[stigmas]").unwrap(), text.find("[specs]").unwrap());
        Model::new(&Character::parse(&format!("{}[stigmas]\n{stigmas}\n{}", &text[..a], &text[b..])).unwrap(), &Library::built_in().data("chanter").unwrap()).unwrap()
    };
    let (a, b) = (build("power_of_the_storm = 25\ntempests_call = 25\nobliterate = 25\nfracturing_blow = 25\nmarchutans_wrath = 25\nensnaring_mark = 25"), build("assault_shock = 25"));
    let mut hits = vec![0; a.class.sources.len()];
    for m in [&a, &b] {
        let c = &m.class;
        let first: Vec<&str> = c.skills.ids().filter(|s| m.equipped[*s] && !c.chains.iter().any(|x| x.steps.contains(s))).map(|s| c.skills[s].name.as_str()).collect();
        let o = fight(m, &format!("dark_crush\nimpactful_crush\n{}\nincandescent_blow if not (incandescent_blow.last or bursting_blow.last)\nonslaught_chain", first.join("\n")), 300.0);
        for (n, s) in hits.iter_mut().zip(c.sources.ids()) {
            *n += o.hits[s];
        }
        for s in c.skills.ids().filter(|s| m.equipped[*s]) {
            assert!(o.casts[s] > 0, "{} was never cast", c.skills[s].name);
        }
    }
    let silent: Vec<_> = a.class.sources.iter().zip(&hits).filter(|x| *x.1 == 0).map(|x| &x.0.name).collect();
    assert!(silent.is_empty(), "never hit: {silent:?}");
}
