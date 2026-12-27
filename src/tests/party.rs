//! What a support's buffs do for the rest of the party.
use super::{close, fixture, opt, parse_with};
use crate::compare::{compare, mean, Settings};
use crate::config::{Character, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::library::Library;

fn build(file: &str, changes: &[(&str, &str)]) -> Result<Model, String> {
    let mut text = fixture(file);
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    Model::new(&Character::parse(&text)?, &Library::built_in().data(file.trim_end_matches(".toml")).unwrap())
}
fn chanter(changes: &[(&str, &str)]) -> Model {
    build("chanter.toml", &[&[("earths_promise = 15", "earths_promise = 0")], changes].concat()).unwrap()
}
fn fight(m: &Model, list: &str, o: Options) -> Outcome {
    Sim::new(m, o, 1).run(&parse_with(m.class, list).unwrap())
}
const NO_MANTRA: (&str, &str) = ("undefeated_mantra = 20", "other = 1");

/// By hand: 15% more damage boost, 100 Critical Hit that the cap of 50% swallows, 5% crit damage, 10% Perfect.
#[test]
fn a_toggle_lifts_the_others() {
    let m = chanter(&[]);
    let lift = fight(&m, "wait if time >= 0", opt(10.0)).lift;
    let boost = 1.0 + (8.89 + 44.26) / 100.0;
    let crit = |more: f64| 1.0 + 0.5 * (0.5 + (36.97 - 5.0 + more) / 100.0);
    let perfect = |x: f64| 1.0 + x * 0.057;
    close(lift, boost / (boost - 0.15) * crit(5.0) / crit(0.0) * perfect(0.3382) / perfect(0.2382), 1e-9);
    // Nobody gets anything from a build without buffs for others.
    assert_eq!(fight(&chanter(&[NO_MANTRA]), "onslaught_chain", opt(10.0)).lift, 1.0);
}
/// 10 combat speed and 10 cooldown reduction for 20 s, and 10% Attack. You get twice that, and they must not.
#[test]
fn they_get_their_own_part_while_it_lasts() {
    let m = chanter(&[NO_MANTRA]);
    let lift = |length: f64| fight(&m, "power_of_the_storm if time < 1", opt(length)).lift - 1.0;
    let attack = |more: f64| ((1551.0 * 1.1159 + 2131.0 / 1.0908 - 1551.0) * (1.0908 + more) + 268.0 - 275.0) * 2.5 + 2900.0;
    // 1,400 Defense less 1,380 Penetration takes 2 off a hit.
    let hit = (attack(0.1) - 2.0) / (attack(0.0) - 2.0);
    let full = hit * (0.5 * 89.0 / 79.0 + 0.5 * 125.0 / 115.0) - 1.0;
    // It starts 0.05 s after the cast at the reference speed.
    close(lift(20.0), full * 19.95 / 20.0, 2e-3);
    close(lift(40.0), full * 20.0 / 40.0, 2e-3);
}
/// Less Defense or tolerance on the target is there for everybody.
#[test]
fn what_weakens_the_target_helps_all() {
    let boss = ("[levels]", "[target]\nboss = true\nraw_defense = 11380\n[levels]");
    let m = chanter(&[NO_MANTRA, ("obliterate = 5", "fracturing_blow = 5"), boss]);
    let lift = fight(&m, "fracturing_blow if time < 1", opt(5.0)).lift;
    assert!(lift > 1.03 && lift < 1.08, "{lift}");
    let with = |x: i64| {
        let m = build("chanter.toml", &[NO_MANTRA, ("earths_promise = 15", &format!("earths_promise = {x}"))]).unwrap();
        fight(&m, "onslaught_chain", opt(60.0)).lift
    };
    // 11% for half of the time, on top of 53.
    close(with(15) - 1.0, 0.5 * 0.11 / 1.5315, 0.01);
    assert_eq!(with(0), 1.0);
}
/// The stat screen has a toggle at the level it had then; another level now changes your stats by the difference.
#[test]
fn toggles_are_on_the_stat_screen() {
    let now = |level: &str, then: &str| chanter(&[("undefeated_mantra = 20", &format!("undefeated_mantra = {level}")), ("[specs]", &format!("[on_screen]\nundefeated_mantra = {then}\n[specs]"))]);
    let (same, lower) = (now("20", "20"), now("19", "20"));
    assert_eq!((same.stats.pve_damage_boost, same.perfect), (44.26, 33.82));
    close(lower.stats.pve_damage_boost, 43.76, 1e-12);
    close(lower.perfect, 23.82, 1e-12);
    // Learning it from nothing gives all of it, and brings the others the same as before.
    let new = now("20", "0");
    close(new.stats.pve_damage_boost, 44.26 + 15.0, 1e-12);
    close(new.critical_hit, 1619.0, 1e-12);
    // Whoever has it from then on is no different to the others: only the stats around it are.
    assert!(new.lift(&crate::party::Gains::default()) == 1.0);
    let bad = build("chanter.toml", &[("[specs]", "[on_screen]\nobliterate = 5\n[specs]")]).err().unwrap();
    assert!(bad.contains("not a toggle"), "{bad}");
}
/// The clock starts with the first damage, and what your party did before that does not count.
#[test]
fn only_time_on_the_clock_counts() {
    let m = chanter(&[]);
    let o = Options { from_hit: true, ..opt(20.0) };
    close(fight(&m, "onslaught_chain", o).lift, fight(&m, "onslaught_chain", opt(20.0)).lift, 1e-9);
}
/// The others are the same players for every build, as good as the first one makes them.
#[test]
fn the_others_stay_the_same() {
    let library = Library::built_in();
    let set = |members: &str| Settings { fights: 5, time: 60.0, vary: 20.0, party: Some(library.party(members).unwrap()), ..Default::default() };
    let r = [parse_with(library.class("chanter").unwrap(), "power_of_the_storm\ntempests_call\nspinning_strike\nonslaught_chain").unwrap()];
    let no = |x: &str| format!("{x}\n");
    let builds = [chanter(&[]), chanter(&[NO_MANTRA, ("[specs]", "[on_screen]\nundefeated_mantra = 20\n[specs]"), ("name = \"A Chanter\"", &no("name = \"Without\""))])];
    let rows = compare(&set("default"), &builds, &r).unwrap();
    let of = |x: &str| rows.iter().find(|r| r.name.starts_with(x)).unwrap();
    let (a, b) = (of("A Chanter"), of("Without"));
    let base = |r: &crate::compare::Row| r.party.unwrap() / mean(&r.summary.lift);
    close(base(a), base(b), 1e-12);
    // Players do that much with buffs, so without them it is less.
    close(a.party.unwrap(), (a.dps - a.party.unwrap()) * (99.7 + 3.0 * 100.0) / 85.5, 1e-9);
    // What the others lose without the toggle is far more than what you lose.
    assert!(a.party.unwrap() - b.party.unwrap() > 3.0 * ((a.dps - a.party.unwrap()) - (b.dps - b.party.unwrap())));
    // One of them alone, by name, and somebody unknown.
    let one = compare(&set("sorcerer"), &builds[..1], &r).unwrap();
    close(one[0].party.unwrap(), (one[0].dps - one[0].party.unwrap()) * 104.6 / 85.5, 1e-9);
    assert!(library.party("bard").err().unwrap().contains("unknown member bard"));
}
#[test]
fn the_cleric_has_some_too() {
    let boss = ("[levels]", "[target]\nboss = true\nraw_defense = 7610\n[levels]");
    let m = build("cleric.toml", &[boss, ("debilitating_mark = [1, 3]", "debilitating_mark = [2, 3]")]).unwrap();
    let lift = |list: &str| fight(&m, list, opt(8.0)).lift;
    assert_eq!(lift("wait if time >= 0"), 1.0);
    for x in ["chain_of_torment", "debilitating_mark", "earth_punishment"] {
        assert!(lift(&format!("{x} if {x}.casts < 1")) > 1.0, "{x}");
    }
}
/// Better gear for you does nothing for the others. They used to get it too, which made your buffs worth less to them, and your
/// own upgrades could look like a loss for the party.
#[test]
fn your_gear_is_not_theirs() {
    let library = Library::built_in();
    let set = Settings { fights: 5, time: 60.0, party: Some(library.party("default").unwrap()), ..Default::default() };
    let r = [parse_with(library.class("chanter").unwrap(), "power_of_the_storm\ntempests_call\nspinning_strike\nonslaught_chain").unwrap()];
    let builds = [chanter(&[]), chanter(&[("name = \"A Chanter\"", "name = \"Better\""), ("pve_damage_boost = 44.26", "pve_damage_boost = 74.26")])];
    let rows = compare(&set, &builds, &r).unwrap();
    let of = |x: &str| rows.iter().find(|r| r.name.starts_with(x)).unwrap();
    let (a, b) = (of("A Chanter"), of("Better"));
    close(a.party.unwrap(), b.party.unwrap(), 1e-9);
    assert!(b.dps - b.party.unwrap() > 1.1 * (a.dps - a.party.unwrap()));
}
