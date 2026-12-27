//! The Cleric, a class made of files alone, against hand calculations and what three logged boss fights showed.
use super::classes::hit;
use super::{close, fixture, parse_with};
use crate::class::{Class, Kind};
use crate::classes;
use crate::config::{Character, GameData, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::library::Library;

/// This character with parts of its file replaced.
fn cleric(changes: &[(&str, &str)]) -> Model {
    // Without Radiant Benediction, whose element boost starts with the first hit.
    let mut text = fixture("cleric.toml").replace("radiant_benediction = 18", "radiant_benediction = 0");
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    let data = Library::built_in().data("cleric").unwrap();
    Model::new(&Character::parse(&text).unwrap(), &data).unwrap()
}
const BOSS: (&str, &str) = ("[levels]", "[target]\nboss = true\nraw_defense = 7610\n[levels]");
fn opt(length: f64) -> Options {
    Options { front: 0.0, ..super::opt(length) }
}
fn fight(m: &Model, list: &str, length: f64) -> Outcome {
    Sim::new(m, opt(length), 1).run(&parse_with(m.class, list).unwrap())
}
fn replay(m: &Model, casts: &[(f64, &str)], length: f64) -> Outcome {
    let casts: Vec<_> = casts.iter().map(|(t, s)| (*t, m.class.skill(s).unwrap())).collect();
    Sim::new(m, opt(length), 1).replay(&casts)
}
/// One hit from the side with this tooltip, Attack increase and damage boosts. The dummy takes 275 Attack.
fn damage(ratio: f64, number: f64, increase: f64, boost: f64) -> f64 {
    let gear_and_rest = 1620.0 * 1.1159 + 2254.0 / 1.116 - 1620.0;
    ((gear_and_rest * (1.116 + increase) + 259.0 - 275.0) * ratio + number) * (1.0 + 0.0867 + 0.1576 + boost)
}
fn one(m: &Model, casts: &[(f64, &str)], length: f64, source: &str) -> f64 {
    let (x, n) = hit(m, &replay(m, casts, length), source);
    assert!(n == 1, "{source} hit {n} times");
    x
}
#[test]
fn hits_are_as_in_the_tooltip() {
    let m = cleric(&[]);
    for (skill, ratio, number) in [
        ("earths_retribution", 0.7364, 875.0),
        ("discharge", 3.0897, 3593.0),
        ("judgment_thunder", 1.3167 * 1.12, 1261.0 * 1.12),
        ("bolt", 4.3243 * 3.6, 5500.0 * 3.6),
        ("condemnation", 2.9478 * 1.12, 3086.0 * 1.12),
        ("earth_punishment", 2.21, 3328.0),
    ] {
        close(one(&m, &[(0.0, skill)], 3.0, skill), damage(ratio, number, 0.0, 0.0), 1e-3);
    }
}
/// Let go early, Bolt does 1.4 and 2.1 times its number instead of 3, with the same specialisations and cooldown (4 logged casts).
#[test]
fn bolt_has_three_charge_levels() {
    let m = cleric(&[]);
    for (skill, times, charge) in [("bolt_1", 1.4, 0.5), ("bolt_2", 2.1, 1.0), ("bolt", 3.0, 1.5)] {
        close(one(&m, &[(0.0, skill)], 3.0, "bolt"), damage(4.3243 * 1.2 * times, 5500.0 * 1.2 * times, 0.0, 0.0), 1e-3);
        let k = m.class.skill(skill).unwrap();
        close(m.skills[k].charge, charge / 1.3, 1e-9);
        close(m.cooldown[k], 40.05, 1e-6);
    }
    assert_eq!(fight(&m, "bolt_1\nbolt_2", 39.0).casts.iter().sum::<u32>(), 1);
}
#[test]
fn burns_tick_faster_and_longer_with_levels() {
    let count = |change: &[(&str, &str)], skill: &str| hit(&cleric(change), &replay(&cleric(change), &[(0.0, skill)], 40.0), &format!("{skill}_burn"));
    let ep = "earth_punishment = 20";
    let (all, n) = count(&[], "earth_punishment");
    // Logged 40 ticks in 20 s, each a tenth of the hit.
    assert_eq!(n, 40);
    close(all, damage(2.21, 3328.0, 0.0, 0.0) * 0.1, 1e-9);
    assert_eq!(count(&[(ep, "earth_punishment = 19")], "earth_punishment").1, 20);
    assert_eq!(count(&[(ep, "earth_punishment = 4")], "earth_punishment").1, 10);
    // Chain of Torment: 10, 13 with specialisation 2, and twice as many with 5.
    let chain = "chain_of_torment = [3, 4]";
    for (specs, ticks) in [("[3, 4]", 10), ("[2, 4]", 13)] {
        assert_eq!(count(&[(chain, &format!("chain_of_torment = {specs}"))], "chain_of_torment").1, ticks);
    }
    let high = ("chain_of_torment = 15", "chain_of_torment = 16");
    assert_eq!(count(&[high, (chain, "chain_of_torment = [2, 5]")], "chain_of_torment").1, 26);
}
/// A tick loses its share of the defense, so burns shrink as much as hits. Logs: Ludra with a Sorcerer, three bosses with a Cleric.
#[test]
fn defense_shrinks_ticks_like_hits() {
    let m = cleric(&[BOSS]);
    let each = |s: &str| hit(&m, &replay(&m, &[(0.0, s.trim_end_matches("_burn"))], 40.0), s).0;
    // 7610 less 1610 Penetration is 600 off a hit. A boss gives 20 Boss Attack, and the dummy's 275 no longer count.
    let whole = |ratio: f64, number: f64| damage(ratio, number + ratio * 295.0 - 600.0, 0.0, 0.0);
    close(each("earth_punishment"), whole(2.21, 3328.0), 1e-9);
    close(each("earth_punishment_burn"), 0.1 * whole(2.21, 3328.0), 1e-9);
    close(each("chain_of_torment_burn"), 0.125 * whole(1.518, 1507.0), 1e-9);
}
#[test]
fn divine_aura_hits_as_long_as_it_stands() {
    // Logged with both: 13 hits, 0.6 s apart.
    for (specs, hits) in [("[]", 5), ("[1, 3]", 8), ("[1, 4]", 9), ("[3, 4]", 13)] {
        let m = cleric(&[("divine_aura = [3, 4]", &format!("divine_aura = {specs}"))]);
        let o = replay(&m, &[(0.0, "divine_aura")], 15.0);
        let (x, n) = hit(&m, &o, "divine_aura");
        assert_eq!(n, hits, "{specs}");
        close(x, damage(6.88, 7208.0, 0.0, 0.0) / 5.0, 1e-9);
        // The aura is faster, not you.
        let s = |x| m.class.skill(x).unwrap();
        close(m.gap[s("divine_aura")][s("bolt")], 0.155, 1e-9);
    }
}
#[test]
fn auras_and_buffs() {
    let m = cleric(&[]);
    // Divine Aura locks your buffs at the cast. Noble Aura uses those of the moment.
    let prayer = |cast: f64| replay(&m, &[(0.0, "divine_aura"), (0.1, "noble_aura"), (cast, "prayer_of_amplification"), (2.0, "judgment_thunder")], 9.0);
    let (late, early) = (prayer(1.0), prayer(20.0));
    assert_eq!(hit(&m, &late, "divine_aura").0, hit(&m, &early, "divine_aura").0);
    let noble = |o: &Outcome| hit(&m, o, "noble_aura");
    assert!(noble(&late).1 == noble(&early).1 && noble(&late).0 > 1.2 * noble(&early).0);
    // It attacks with your hits, at most every 2.05 s, and not at all without them.
    assert_eq!(noble(&replay(&m, &[(0.0, "noble_aura")], 20.0)).1, 0);
    let n = noble(&fight(&m, "noble_aura\nretribution_chain", 100.0)).1;
    assert!((40..=48).contains(&n), "{n}");
    assert!(m.class.sources.iter().find(|x| x.name == "noble_aura").unwrap().kind == Kind::Triggered);
}
#[test]
fn prayer_and_the_debuff_add_up() {
    let bolt = (4.3243 * 3.6, 5500.0 * 3.6);
    let prayed = [(0.0, "prayer_of_amplification"), (1.0, "bolt")];
    for (level, attack, boost) in [(4, 0.20, 0.0), (19, 0.20, 0.20), (20, 0.35, 0.20)] {
        let m = cleric(&[("prayer_of_amplification = 20", &format!("prayer_of_amplification = {level}"))]);
        close(one(&m, &prayed, 3.0, "bolt"), damage(bolt.0, bolt.1, attack, boost), 1e-3);
    }
    // Chain of Torment: 5 points, 15 with specialisation 4.
    for (specs, boost) in [("[1]", 0.05), ("[3, 4]", 0.15)] {
        let m = cleric(&[("chain_of_torment = [3, 4]", &format!("chain_of_torment = {specs}"))]);
        close(one(&m, &[(0.0, "chain_of_torment"), (1.0, "bolt")], 3.0, "bolt"), damage(bolt.0, bolt.1, 0.0, boost), 1e-3);
    }
    // Earth's Blessing gives 10% Attack from level 15.
    for (level, attack) in [(14, 0.0), (15, 0.10)] {
        let m = cleric(&[("earth_punishment = 20", &format!("earth_punishment = {level}"))]);
        close(one(&m, &[(0.0, "earth_punishment"), (1.0, "bolt")], 3.0, "bolt"), damage(bolt.0, bolt.1, attack, 0.0), 1e-3);
    }
    // Half of two passives once more: 63 x 1.5 for the extra damage, and numbers that grow with their levels.
    let m = cleric(&[]);
    let grace = |casts: &[(f64, &str)]| one(&m, casts, 3.0, "empyrean_lords_grace");
    close(grace(&prayed), 1.5 * damage(0.63, 727.0, 0.35, 0.20), 1e-3);
    close(grace(&prayed[1..]), damage(0.63, 727.0, 0.0, 0.0), 1e-3);
    // Levels 16 and 17: half of 100 + 15 x 5 Critical Hit, of 3.2 Double, and of 10.5 + 16 x 0.5 crit damage.
    for (name, x) in [("half_of_lords_grace_crit", 87.5), ("half_of_lords_grace_double", 1.6), ("half_of_earths_grace", 9.25)] {
        close(m.numbers[name], x, 1e-9);
    }
    let none = cleric(&[("empyrean_lords_grace = 16", "empyrean_lords_grace = 0")]);
    assert_eq!(none.numbers["half_of_lords_grace_crit"], 0.0);
    // Radiant Benediction 18 is 5.4% for everything that lands after the hit that gives it.
    assert_eq!(m.numbers["radiant_element"], 0.0);
    let radiant = cleric(&[("radiant_benediction = 0", "radiant_benediction = 18")]);
    let ticks = |m: &Model| hit(m, &replay(m, &[(0.0, "judgment_thunder"), (0.5, "earth_punishment")], 40.0), "earth_punishment_burn").0;
    close(ticks(&radiant), 1.054 * ticks(&m), 1e-9);
}
/// Debilitating Mark 2: 15% less Defense, which matters only where the Defense is known. 7,610 become 6,468.5: 114.15 less off a hit.
#[test]
fn less_defense_under_the_mark() {
    let mark = ("debilitating_mark = [1, 3]", "debilitating_mark = [2, 3]");
    let casts = [(0.0, "debilitating_mark"), (1.0, "earth_punishment")];
    let hits = |c: &[(&str, &str)]| one(&cleric(c), &casts, 3.0, "earth_punishment");
    close(hits(&[BOSS, mark]) - hits(&[BOSS]), 114.15 * (1.0 + 0.0867 + 0.1576), 1e-3);
    close(hits(&[mark]), hits(&[]), 1e-9);
}
/// With Judgment Thunder 5 one press of Divine Punishment hits twice, each time in full (NotMeter: 2,628 hits from 1,316 casts).
#[test]
fn divine_punishment_hits_twice() {
    let high = ("judgment_thunder = 15", "judgment_thunder = 16");
    let count = |specs: &str| {
        let m = cleric(&[high, ("judgment_thunder = [2, 4]", specs)]);
        let o = fight(&m, "judgment_thunder", 60.0);
        let casts = o.casts[m.class.skill("divine_punishment").unwrap()];
        let (size, hits) = hit(&m, &replay(&m, &[(0.0, "divine_punishment")], 3.0), "divine_punishment");
        (casts, hits, size)
    };
    let (one, two) = (count("judgment_thunder = [2, 4]"), count("judgment_thunder = [2, 5]"));
    assert_eq!((one.1, two.1), (1, 2));
    assert_eq!((one.0, one.2), (two.0, two.2));
}
#[test]
fn condemnation_is_open_for_a_moment() {
    let m = cleric(&[]);
    let first = |opener: &str| {
        let o = fight(&m, &format!("opener:\n{opener}\npriority:\ncondemnation"), 12.0);
        o.casts[m.class.skill("condemnation").unwrap()]
    };
    assert_eq!(first("prayer_of_amplification"), 0);
    // 2 s is shorter than its cooldown of 2.65 s, and so is what 3 s leave after the pause.
    assert_eq!((first("debilitating_mark"), first("chain_of_torment")), (1, 1));
    // It is not used up: without a cooldown it goes on as long as it is open (LOG: the buff outlives the cast).
    let free = cleric(&[("condemnation = 14", "condemnation = 16"), ("condemnation = [2, 4]", "condemnation = [2, 5]")]);
    assert!(fight(&free, "opener:\nchain_of_torment\npriority:\ncondemnation", 12.0).casts[m.class.skill("condemnation").unwrap()] >= 5);
}
#[test]
fn discharge_comes_by_chance_and_brings_bolt_closer() {
    let m = cleric(&[]);
    let list = "discharge\nretribution_chain";
    let (tl, d) = (m.class.skill("thunder_and_lightning").unwrap(), m.class.skill("discharge").unwrap());
    let share = |m: &Model| {
        let (a, b) = (0..40).map(|i| Sim::new(m, opt(100.0), i).run(&parse_with(m.class, list).unwrap())).fold((0, 0), |s, o| (s.0 + o.casts[tl], s.1 + o.casts[d]));
        f64::from(b) / f64::from(a)
    };
    assert!((share(&m) - 0.5).abs() < 0.03);
    // Specialisation 2 promises more, but logs show none.
    assert!((share(&cleric(&[("earths_retribution = [2, 4]", "earths_retribution = [1, 4]")])) - 0.5).abs() < 0.03);
    // 45 s less 11% are 40.05 s, and every Discharge takes 7 off.
    let bolts = |spec: &str| {
        let m = cleric(&[("earths_retribution = [2, 4]", spec)]);
        fight(&m, &format!("bolt\n{list}"), 300.0).casts[m.class.skill("bolt").unwrap()]
    };
    let (with, without) = (bolts("earths_retribution = [2, 4]"), bolts("earths_retribution = [1, 2]"));
    assert_eq!(without, 8);
    assert!(with >= 20, "{with}");
}
/// The rotation in rotations/ casts what it should, and every damaging skill can be cast and hits.
#[test]
fn everything_can_happen() {
    let build = |stigmas: &str| {
        let text = fixture("cleric.toml");
        let (a, b) = (text.find("[stigmas]").unwrap(), text.find("[specs]").unwrap());
        Model::new(&Character::parse(&format!("{}[stigmas]\n{stigmas}\n{}", &text[..a], &text[b..])).unwrap(), &Library::built_in().data("cleric").unwrap()).unwrap()
    };
    let (a, b) = (build("prayer_of_amplification = 25\nearth_punishment = 25\nnoble_aura = 25\npower_burst = 25\nvoice_of_doom = 25\nroot = 25"), build("assault_mark = 25"));
    let mut hits = vec![0; a.class.sources.len()];
    for m in [&a, &b] {
        let all: Vec<&str> = m.class.skills.ids().filter(|s| m.equipped[*s] && !m.class.chains.iter().any(|c| c.steps[1..].contains(s))).map(|s| m.class.skills[s].name.as_str()).collect();
        let o = fight(m, &all.join("\n").replace("earths_retribution\n", "").replace("judgment_thunder\n", "").chars().chain("\njudgment_thunder if earths_retribution.last or thunder_and_lightning.last\nearths_retribution".chars()).collect::<String>(), 300.0);
        for (n, s) in hits.iter_mut().zip(m.class.sources.ids()) {
            *n += o.hits[s];
        }
        // The early Bolts share its button, so there they never get a turn.
        for s in m.class.skills.ids().filter(|s| m.equipped[*s] && m.class.skills[*s].button == *s) {
            assert!(o.casts[s] > 0, "{} was never cast", m.class.skills[s].name);
        }
    }
    let silent: Vec<_> = a.class.sources.iter().zip(&hits).filter(|x| *x.1 == 0).map(|x| &x.0.name).collect();
    assert!(silent.is_empty(), "never hit: {silent:?}");
}
/// The words this class brought: used wrongly, they are refused.
#[test]
fn mistakes_in_the_new_words() {
    let file = std::fs::read_to_string(super::root("data/cleric/class.toml")).unwrap();
    for (from, to, says) in [
        ("lasts = \"divine_aura_lasts\" }", "lasts = \"divine_aura_lasts\", hits = 5 }", "needs `hits`, or `every` and `lasts`"),
        ("every = \"divine_aura_step\", lasts", "lasts", "needs `hits`, or `every` and `lasts`"),
        ("hits_faster = 1.5, delays = [\"divine_aura_step\"]", "hits_faster = 1.5", "`delays`"),
        ("hits_faster = 1.5", "hits_faster = 1.5, faster = 1.5", "`delays`"),
        ("hits_faster = 1.5", "mp_add = 1", "`delays`"),
    ] {
        assert!(file.contains(from), "{from}");
        let e = Class::parse(&file.replacen(from, to, 1)).err().unwrap_or_else(|| panic!("accepted: {to}"));
        assert!(e.contains(says), "{to}: {e}");
    }
    let me = classes::ALL.iter().find(|x| x.name == "cleric").unwrap();
    for (from, to, says) in [
        ("of = \"radiant_benediction\"", "of = \"radiant\"", "unknown skill or passive radiant"),
        ("discharge_chance = 0.5", "discharge_chance = 0.5\nradiant_element = 1.0", "is there twice"),
        ("radiant_element = {", "radiant = {", "has no radiant_element"),
        ("[per_level]", "[per_level]\nmore = { of = \"earths_grace\", first = 1.0, more = 1.0 }", "nothing uses more"),
        ("tick = 0.125", "tick_every = 0.0\ntick = 0.125", "tick_every"),
    ] {
        assert!(me.skills.contains(from), "{from}");
        let e = GameData::parse((me.class)(), classes::GAME, &me.skills.replacen(from, to, 1), me.timing).err().unwrap_or_else(|| panic!("accepted: {to}"));
        assert!(e.contains(says), "{to}: {e}");
    }
}
