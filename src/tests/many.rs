//! Many fights: which ones, their averages, and what is worked out from those.
use super::{parse, parse_casts, close, load, rotation, FULL};
use crate::compare::{average, compare, mean, one_fight, replay, sd, Row, Settings, Summary};
use crate::engine::{Options, Outcome, Sim};
use crate::classes::sorcerer::skill;

fn few() -> Settings {
    Settings { fights: 50, time: 20.0, vary: 40.0, ..Default::default() }
}
/// A summary of fights of one second with this damage.
fn fights(damage: &[f64]) -> Summary {
    average(damage.len(), |i| (1.0, Outcome { damage: damage[i], ..Default::default() }))
}

/// The numbers of many fights are those of the single fights in order, whatever the core count.
#[test]
fn many_fights_are_the_single_ones() {
    let (set, m, r) = (few(), load("rare"), rotation("rare"));
    let rows = compare(&set, std::slice::from_ref(&m), std::slice::from_ref(&r)).unwrap();
    let single: Vec<Outcome> = (0..50).map(|i| Sim::new(&m, set.options(set.length(i)), set.seed(i)).run(&r)).collect();
    for (i, o) in single.iter().enumerate() {
        assert_eq!(rows[0].summary.dps[i], o.damage / set.length(i));
    }
    close(rows[0].summary.damage, mean(&single.iter().map(|o| o.damage).collect::<Vec<_>>()), 1e-12);
    // The one on record has the full length, not that of the first of them.
    let (length, o) = one_fight(&set, &m, &r).unwrap();
    assert_eq!((length, o.damage), (20.0, Sim::new(&m, set.options(20.0), set.seed(0)).run(&r).damage));
}
#[test]
fn every_seed_has_its_own_fights() {
    let seeds = |seed| (0..1000).map(|i| Settings { seed, ..few() }.seed(i)).collect::<Vec<_>>();
    let all: std::collections::HashSet<u64> = [0, 1, 2, 7920, u64::MAX].into_iter().flat_map(seeds).collect();
    assert_eq!(all.len(), 5000);
}
#[test]
fn lengths_spread_evenly() {
    let l: Vec<f64> = (0..2000).map(|i| few().length(i)).collect();
    // 20 s and 40% either way: 12 to 28 s.
    assert!(l.iter().all(|x| (12.0..28.0).contains(x)));
    assert!(l.iter().any(|x| *x < 12.2) && l.iter().any(|x| *x > 27.8));
    close(mean(&l), 20.0, 0.01);
    // An even spread of width 16 has a standard deviation of 16 / sqrt(12).
    close(sd(&l), 16.0 / 12f64.sqrt(), 0.02);
}
#[test]
fn gains_and_margins() {
    let first = Row::new(crate::classes::sorcerer::class(), "a".into(), fights(&[100.0, 200.0, 300.0, 400.0]), None);
    assert_eq!((first.dps, first.gain, first.margin), (250.0, None, None));
    // Squares of 150, 50, 50 and 150 over 3, then the root: 129.1 of 250.
    close(first.spread.unwrap(), 100.0 * (50000.0f64 / 3.0).sqrt() / 250.0, 1e-12);
    // Gains of 10, 20, 30 and 40: 25 on average, standard deviation 12.91, over 2 for the four fights.
    let row = Row::new(crate::classes::sorcerer::class(), "b".into(), fights(&[110.0, 220.0, 330.0, 440.0]), Some(&first));
    close(row.gain.unwrap(), 10.0, 1e-12);
    close(row.margin.unwrap(), 100.0 * 1.96 * (500.0f64 / 3.0).sqrt() / 2.0 / 250.0, 1e-12);
    // The same gain every fight leaves no doubt, however much the fights vary.
    let row = Row::new(crate::classes::sorcerer::class(), "c".into(), fights(&[90.0, 190.0, 290.0, 390.0]), Some(&first));
    close(row.gain.unwrap(), -4.0, 1e-12);
    assert_eq!(row.margin, Some(0.0));
}
#[test]
fn best_first_but_compared_with_the_first() {
    let poor = parse("poor", "steel_barrier\nflame_arrow_chain if time < 5").unwrap();
    let rows = compare(&few(), &[load(FULL)], &[poor, rotation("double_hellfire")]).unwrap();
    assert_eq!(rows.iter().map(|r| r.gain.is_none()).collect::<Vec<_>>(), [false, true]);
    assert!(rows[0].dps > rows[1].dps && rows[0].gain.unwrap() > 100.0);
}
#[test]
fn casts_files() {
    let casts = parse_casts("2 wish\n# nothing\n1.5 blaze # x\n").unwrap();
    assert_eq!(casts, [(1.5, skill::Blaze), (2.0, skill::Wish)]);
    let (set, m) = (few(), load(FULL));
    let s = replay(&set, &m, &casts);
    let all: Vec<f64> = (0..50).map(|i| Sim::new(&m, Options { length: 20.0, ..set.options(0.0) }, set.seed(i)).replay(&casts).damage).collect();
    close(s.damage, mean(&all), 1e-12);
}
