use crate::config::{self, real_cooldown, Character, GameData, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::library::Library;
use crate::rotation::{self, Rotation};
use crate::class::{Skill, Src};
use sorcerer::{buff, skill::*, src};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

mod chanter;
mod classes;
mod cleric;
mod fight;
mod input;
mod levels;
mod many;
mod party;
mod rogue;
mod rules;
mod sorcerer;
mod stats;

// Battle Enhance in the damage boost pile.
const BATTLE: f64 = 2.355 / 2.255;
/// The reference character's hit with a tooltip of this share of Attack and this number, without buffs, before crit and the like.
/// The Power Shard is 1.1137, or 1 without.
fn hit(ratio: f64, number: f64, shard: f64) -> f64 {
    let gear = 3276.0 * 1.32 * shard;
    let attack = (gear + 5605.0 / 1.369 - 3276.0) * 1.369 + 324.0 + 34.0 - 175.0;
    (attack * ratio + number) * 2.255
}
/// Real damage per tooltip point of Flame Arrow with no buffs or consumables. The logs give 2.78.
fn plain() -> f64 {
    hit(0.63, 848.0, 1.0) / 4378.5
}
fn parse(file: &str, text: &str) -> Result<Rotation, String> {
    rotation::parse(sorcerer::class(), file, text)
}
fn parse_with(class: &crate::class::Class, text: &str) -> Result<Rotation, String> {
    rotation::parse(class, "t", text)
}
fn parse_casts(text: &str) -> Result<Vec<(f64, Skill)>, String> {
    rotation::parse_casts(sorcerer::class(), text)
}
fn expr(text: &str) -> Result<rotation::Expr, String> {
    rotation::expr(sorcerer::class(), text)
}
fn root(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}
/// A frozen character file: changes to characters/ and data/ do not reach the tests.
fn load(character: &str) -> Model {
    with(character, &[]).unwrap()
}
/// The same with some values changed. A list becomes specialisations, a whole number a level, and stigmas are all level 20.
fn with(character: &str, changes: &[(&str, &str)]) -> Result<Model, String> {
    let mut file: toml::Table = fixture(&format!("{character}.toml")).parse().unwrap();
    for (key, value) in changes {
        let value = format!("x = {value}").parse::<toml::Table>().unwrap().remove("x").unwrap();
        if let ("stigmas", Some(list)) = (*key, value.as_array()) {
            file["stigmas"] = toml::Value::Table(list.iter().map(|x| (x.as_str().unwrap().to_string(), 20.into())).collect());
            continue;
        }
        let known = ["stats", "consumables", "stigmas"].into_iter().find(|s| file[*s].get(key).is_some());
        let section = known.unwrap_or(match value {
            toml::Value::Array(_) => "specs",
            _ if *key == "boss" || *key == "defense" || key.ends_with("_resist") || key.ends_with("_tolerance") => "target",
            _ if sorcerer::class().stigmas().any(|s| sorcerer::class().skills[s].name == *key) => "stigmas",
            _ => "levels",
        });
        file.entry(section).or_insert(toml::Table::new().into()).as_table_mut().unwrap().insert(key.to_string(), value);
    }
    Model::new(&file.try_into().unwrap(), &DATA)
}
static DATA: LazyLock<Arc<GameData>> = LazyLock::new(|| Library::with(&root("tests/fixtures/data")).unwrap().data("sorcerer").unwrap());
fn fixture(file: &str) -> String {
    std::fs::read_to_string(root("tests/fixtures").join(file)).unwrap()
}
fn rotation(name: &str) -> Rotation {
    parse(name, &fixture(&format!("{name}.txt"))).unwrap()
}
/// The build most tests use: all consumables, Multi-Hit Hellfire.
const FULL: &str = "reference_multihit_hellfire";
const BARE: &str = "reference_no_consumables";
fn model() -> Model {
    load(FULL)
}
fn opt(length: f64) -> Options {
    Options { length, luck: false, end_hp: 100.0, record: true, dummy: false, from_hit: false, close: false, front: 1.0, back: 0.0, late: 0.0 }
}
fn play(m: &Model, casts: &[(f64, Skill)], length: f64) -> Outcome {
    Sim::new(m, opt(length), 1).replay(casts)
}
fn per_hit(o: &Outcome, s: Src) -> f64 {
    o.neutral[s] / o.hits[s] as f64
}
fn close(a: f64, b: f64, tol: f64) {
    assert!((a / b - 1.0).abs() < tol, "{a} is not within {tol} of {b}");
}
#[test]
fn cooldowns_match_the_game() {
    for (base, real) in [(5.0, 4.0), (10.0, 8.05), (20.0, 16.15), (30.0, 24.25), (45.0, 36.4), (60.0, 48.5)] {
        assert!((real_cooldown(base, 19.1) - real).abs() < 1e-6, "{base}");
    }
}
#[test]
fn flame_arrow_without_buffs_is_the_reference() {
    let o = play(&model(), &[(0.0, FlameArrow)], 1.0);
    close(per_hit(&o, src::FlameArrow), hit(0.63, 848.0, 1.1137) * BATTLE, 1e-6);
}
#[test]
fn buffs_match_the_log() {
    let m = model();
    let none = per_hit(&play(&m, &[(2.0, FlameArrow)], 3.0), src::FlameArrow);
    let with = |c: &[(f64, Skill)]| {
        let mut c = c.to_vec();
        c.push((2.0, FlameArrow));
        per_hit(&play(&m, &c, 3.0), src::FlameArrow) / none
    };
    close(with(&[(0.0, Wish)]), 1.23, 0.005);
    close(with(&[(0.0, ElementEnhancement)]), 1.435, 0.005);
    let both = with(&[(0.0, Wish), (0.2, ElementEnhancement)]);
    close(both, 1.72, 0.007);
    close(with(&[(0.0, Wish), (0.2, ElementEnhancement), (0.5, WintersShackles)]) / both, 1.029, 0.006);
    close(with(&[(0.0, DelayedExplosion)]), 1.25, 1e-9);
}
#[test]
fn overheated_alternates_and_expires() {
    let m = model();
    let big = |gap: f64| {
        let o = play(&m, &[(0.0, Hellfire), (gap, Hellfire), (gap + 2.0, Hellfire)], gap + 3.0);
        o.log.iter().map(|x| x.2 == Some(buff::Overheated)).collect::<Vec<_>>()
    };
    assert_eq!(big(6.9), [false, true, false]);
    // The 7 s start 0.29 s after the release, and 0.1 s must be left.
    assert_eq!(big(7.25), [false, false, true]);
    let o = play(&m, &[(0.0, Hellfire), (3.0, Hellfire)], 5.0);
    close(per_hit(&o, src::HellfireBig) / per_hit(&o, src::Hellfire), 2.5, 1e-9);
}
#[test]
fn cooldown_interactions() {
    let m = model();
    let too_early = |c: &[(f64, Skill)]| !play(&m, c, 60.0).warnings.is_empty();
    // Hellfire: 24.25 s, less 10 s each for a Firestorm and a Wish.
    assert!(too_early(&[(0.0, Hellfire), (24.0, Hellfire)]));
    assert!(!too_early(&[(0.0, Hellfire), (24.3, Hellfire)]));
    assert!(!too_early(&[(0.0, Hellfire), (1.0, Firestorm), (1.5, Wish), (4.3, Hellfire)]));
    assert!(too_early(&[(0.0, Hellfire), (1.0, Firestorm), (1.5, Wish), (4.0, Hellfire)]));
    // Wish takes 10 s off itself, and Blaze 3 s once per cast.
    assert!(!too_early(&[(0.0, Wish), (38.55, Wish)]));
    assert!(too_early(&[(0.0, Wish), (38.0, Wish)]));
    assert!(!too_early(&[(0.0, Wish), (1.0, FlameArrow), (2.0, Blaze), (35.55, Wish)]));
    assert!(too_early(&[(0.0, Wish), (1.0, FlameArrow), (2.0, Blaze), (35.0, Wish)]));
    // Pyroclasm resets Blaze when it hits.
    let reset = |t| [(0.0, FlameArrow), (0.6, Blaze), (0.9, Burst), (1.3, Pyroclasm), (t, Blaze)];
    assert!(!too_early(&reset(1.7)));
    assert!(too_early(&reset(1.5)));
}
#[test]
fn summons_lock_buffs_but_not_the_debuff() {
    let m = model();
    let plain = per_hit(&play(&m, &[(0.0, BittercoldWind)], 2.0), src::Bittercold);
    // Wish 0.3 s after the cast comes too late for the summon.
    let late = per_hit(&play(&m, &[(0.0, BittercoldWind), (0.3, Wish)], 2.0), src::Bittercold);
    close(late, plain, 1e-9);
    let early = per_hit(&play(&m, &[(0.0, Wish), (0.3, BittercoldWind)], 2.0), src::Bittercold);
    close(early / plain, 1.23, 0.005);
    let debuff = per_hit(&play(&m, &[(0.0, BittercoldWind), (0.1, DelayedExplosion)], 2.0), src::Bittercold);
    close(debuff / plain, 1.25, 1e-9);
}
#[test]
fn explosion_does_not_get_its_own_debuff_or_set_anything_off() {
    let o = play(&model(), &[(0.0, DelayedExplosion)], 6.0);
    close(per_hit(&o, src::DelayedExplosion), hit(1.89, 3127.0, 1.0) * BATTLE, 1e-9);
    assert_eq!(o.hits.iter().sum::<u32>(), 1);
}
#[test]
fn hits_per_cast() {
    let o = play(&model(), &[(0.0, FlameArrow), (1.0, Blaze), (2.0, Firestorm), (3.0, BittercoldWind), (5.0, FireWall)], 12.0);
    let h = |s: Src| o.hits[s];
    assert_eq!((h(src::Blaze), h(src::BlazeDelayed), h(src::Firestorm), h(src::Bittercold), h(src::FireWall)), (1, 1, 5, 20, 15));
    close(o.neutral[src::Firestorm], 1.45 * hit(2.31, 12560.0 / 5.0, 1.1137) * BATTLE, 1e-6);
}
#[test]
fn chain_expires_after_three_seconds() {
    let r = parse("t", "opener:\nflame_arrow\npriority:\nwait if time < 4\nflame_arrow_chain").unwrap();
    let o = Sim::new(&model(), opt(4.5), 1).run(&r);
    assert_eq!(o.log.iter().map(|x| x.1).collect::<Vec<_>>(), [FlameArrow, FlameArrow, Burst]);
}
#[test]
fn average_luck_equals_rolled_luck() {
    let rolled = |m: &Model, c: &[(f64, Skill)], seed| Sim::new(m, Options { luck: true, ..opt(5.0) }, seed).replay(c);
    // With chances of 0 and 100% nothing is left to luck, so both must agree to the last digit.
    let sure = [("critical_hit", "0.0"), ("double", "100.0"), ("perfect", "100.0"), ("multi_hit", "0.0"), ("blaze", "[3, 4]"), ("hellfire", "[4]")];
    let (m, c) = (with(BARE, &sure).unwrap(), [(0.0, Hellfire), (1.0, Blaze)]);
    let (a, b) = (rolled(&m, &c, 1), play(&m, &c, 5.0));
    for s in [src::Hellfire, src::Blaze, src::BlazeDelayed] {
        close(a.by[s], b.by[s], 1e-9);
    }
    // Real chances, one Flame Arrow at a time and then whole fights.
    let (m, c, k) = (load(BARE), [(0.0, FlameArrow)], src::FlameArrow);
    let mean = (0..40000).map(|i| rolled(&m, &c, i).by[k]).sum::<f64>() / 40000.0;
    close(mean, play(&m, &c, 5.0).by[k], 0.008);
    let (m, r) = (model(), rotation("double_hellfire"));
    let total = |luck: bool| (0..600).map(|i| Sim::new(&m, Options { luck, record: false, ..opt(60.0) }, i).run(&r).damage).sum::<f64>();
    close(total(true), total(false), 0.01);
}
#[test]
fn same_seed_same_fight() {
    let (m, r) = (model(), rotation("double_hellfire"));
    let f = |s| Sim::new(&m, opt(60.0), s).run(&r).damage;
    assert_eq!(f(7), f(7));
    assert_ne!(f(7), f(8));
}
#[test]
fn uptime_is_right_and_never_double_counted() {
    let o = play(&model(), &[(0.0, Wish), (10.0, Wish)], 60.0);
    close(o.uptime[buff::Wish], 30.0, 1e-6);
}
#[test]
fn rotations_never_break_a_cooldown() {
    let m = model();
    for name in ["double_hellfire_guide", "double_hellfire", "hellfire_on_cooldown"] {
        let o = Sim::new(&m, opt(180.0), 3).run(&rotation(name));
        let again = Sim::new(&m, opt(180.0), 3).replay(&o.log.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>());
        assert!(again.warnings.is_empty(), "{name}: {:?}", again.warnings);
        assert!(o.warnings.is_empty());
    }
}
#[test]
fn specialisations_change_the_model() {
    let mobile = with(FULL, &[("hellfire", "[1, 3, 5]")]).unwrap();
    let (a, b) = (play(&model(), &[(0.0, Hellfire)], 1.0), play(&mobile, &[(0.0, Hellfire)], 1.0));
    let k = src::Hellfire;
    assert_eq!(a.neutral[k], b.neutral[k]);
    close(a.by[k] / b.by[k], 1.14, 0.01);
    let no_reset = with(FULL, &[("flame_arrow", "[3, 4]")]).unwrap();
    let c = [(0.0, FlameArrow), (0.6, Blaze), (0.9, Burst), (1.3, Pyroclasm), (1.9, Blaze)];
    assert_eq!(play(&no_reset, &c, 3.0).warnings.len(), 1);
    let slow = with(FULL, &[("hellfire", "[4]")]).unwrap();
    assert!((slow.cooldown[Hellfire] - 36.4).abs() < 1e-6);
}
#[test]
fn bad_input_is_refused() {
    let e = |key: &str, value: &str| with(FULL, &[(key, value)]).err().unwrap();
    assert!(e("hellfire", "[1, 3, 4, 5]").contains("at most 3"));
    assert!(e("hellfire", "[1, 1]").contains("twice"));
    assert!(e("frost_burst", "[5]").contains("not built"));
    assert!(e("helfire", "[1]").contains("unknown skill helfire"));
    let bad = |from: &str, to: &str| Character::parse(&fixture("reference_multihit_hellfire.toml").replace(from, to)).err().unwrap();
    assert!(bad("double =", "duble =").contains("duble"));
    assert!(bad("cold_storm = 20", "fire_wall = 20").contains("duplicate key"));
    for bad in ["hellfier", "wait", "hellfire if", "hellfire if wish", "hellfire if wish.up up", "hellfire if 1 < 2 < 3", "burst", "blaze if (time < 3"] {
        assert!(parse("t", bad).is_err(), "{bad}");
    }
    assert!(parse("t", "hellfire\nblaze if nope.up").err().unwrap().contains("line 2"));
}
#[test]
fn conditions_follow_the_usual_order() {
    let v = |s: &str| expr(s).unwrap().eval(&|_| 5.0);
    assert_eq!(v("1 + 2 * 3"), 7.0);
    assert_eq!(v("time > 4 and not time > 6"), 1.0);
    assert_eq!(v("time < 4 and time > 1 or 1"), 1.0);
    assert_eq!(v("not (time > 4 or mp < 1)"), 0.0);
    assert_eq!(v("10 - 3 - 2"), 5.0);
    assert_eq!(v("time == 5"), 1.0);
}
#[test]
fn winters_illusion_follows_shackles() {
    let m = with(FULL, &[("winters_shackles", "[3, 4, 5]")]).unwrap();
    let c = [(0.0, ElementEnhancement), (0.2, Wish), (0.5, WintersShackles), (1.0, WintersIllusion)];
    let o = play(&m, &c, 2.0);
    // Real casts with these buffs up: 1.29 times Shackles, because Fragments is up by then.
    close(per_hit(&o, src::WintersIllusion) / per_hit(&o, src::Shackles), 1.293, 0.005);
    let r = parse("t", "priority:\nwinters_shackles\nwinters_illusion\nflame_arrow_chain").unwrap();
    let n = |m: &Model| Sim::new(m, opt(60.0), 1).run(&r).casts[WintersIllusion];
    assert_eq!((n(&m), n(&model())), (3, 0));
}
/// Held in the game's Macro another skill goes first: Flame Arrow 0.34 s after Shackles, Illusion at 0.45, Burst at 0.80 (30 casts).
#[test]
fn another_skill_fits_between_shackles_and_illusion() {
    let r = parse("t", "opener:\nwinters_shackles\npriority:\nwinters_illusion\nflame_arrow_chain").unwrap();
    let start = |speed: &str| {
        let mut m = with(BARE, &[("winters_shackles", "[1, 4, 5]"), ("combat_speed", speed)]).unwrap();
        m.jitter = 0.0;
        let log = Sim::new(&m, opt(3.0), 1).run(&r).log;
        assert_eq!([log[0].1, log[1].1, log[2].1, log[3].1], [WintersShackles, FlameArrow, WintersIllusion, Burst]);
        [log[1].0, log[2].0, log[3].0]
    };
    for (t, want) in start("75.33").iter().zip([0.355, 0.455, 0.805]) {
        close(*t, want, 0.011);
    }
    // All of it follows the combat speed.
    for (t, want) in start("50.0").iter().zip([0.355, 0.455, 0.805]) {
        close(*t, want * 175.33 / 150.0, 0.011);
    }
    // With nothing else to press it waits until it opens, and not longer.
    let alone = parse("t", "opener:\nwinters_shackles\npriority:\nwinters_illusion").unwrap();
    let mut m = with(BARE, &[("winters_shackles", "[1, 4, 5]"), ("combat_speed", "75.33")]).unwrap();
    m.jitter = 0.0;
    let log = Sim::new(&m, opt(3.0), 1).run(&alone).log;
    assert_eq!(log[1].1, WintersIllusion);
    close(log[1].0, 0.42, 0.011);
}
/// The rotation that ships casts Illusion after every Shackles if the build has it, and runs without it.
#[test]
fn the_main_rotation_uses_illusion() {
    let data = Library::built_in();
    let r = crate::rotation::load(&data, &root("rotations/sorcerer/main.txt")).unwrap();
    let casts = |specs: &str| {
        let c = Sim::new(&with(FULL, &[("winters_shackles", specs)]).unwrap(), opt(120.0), 1).run(&r).casts;
        (c[WintersShackles], c[WintersIllusion])
    };
    let (shackles, illusion) = casts("[1, 4, 5]");
    assert!(shackles >= 5 && illusion + 1 >= shackles, "{shackles} {illusion}");
    assert_eq!(casts("[1, 3, 5]").1, 0);
}
#[test]
fn hellfire_burn_refreshes() {
    let m = with(FULL, &[("hellfire", "[2, 4, 5]")]).unwrap();
    let ticks = |c: &[(f64, Skill)]| play(&m, c, 30.0).hits[src::HellfireBurn];
    assert_eq!(ticks(&[(0.0, Hellfire)]), 10);
    // On the training dummy: 13,024 / 12,896 / 13,050 a tick, no consumables.
    let tick = play(&m, &[(0.0, Hellfire)], 15.0).neutral[src::HellfireBurn] / 10.0;
    close(tick / BATTLE, 12990.0, 0.025);
    assert_eq!(ticks(&[(0.0, Hellfire), (5.5, Hellfire)]), 15);
    let o = Sim::new(&m, opt(2.0), 1).run(&parse("t", "hellfire").unwrap());
    // Tooltip: 1.5 s without the skill speed, at your speed.
    close(o.log[0].0, 150.0 / m.base_speed, 1e-9);
}
#[test]
fn ice_chain_alternates_and_bombardment_ignores_wish() {
    let o = Sim::new(&model(), opt(2.0), 1).run(&parse("t", "ice_chain").unwrap());
    assert_eq!(o.log.iter().map(|x| x.1).take(3).collect::<Vec<_>>(), [IceChain, ColdWave, IceChain]);
    let m = with(FULL, &[("stigmas", "['element_enhancement', 'cold_storm', 'fire_wall', 'delayed_explosion', 'assault_bombardment']")]).unwrap();
    let early = |t: f64| !play(&m, &[(0.0, AssaultBombardment), (1.0, Wish), (t, AssaultBombardment)], 100.0).warnings.is_empty();
    assert!(early(96.0));
    assert!(!early(97.1));
}
#[test]
fn matches_the_hits_seen_on_screen() {
    // Seen on the training dummy, no scrolls: main hit 144,010, four of 3,512, total 158,058.
    // Vitality Evaporation did 7,712 beside it.
    let m = with(FULL, &[("combat_speed_scroll", "0.0"), ("battle_enhance_scroll", "false"), ("power_shard", "false")]).unwrap();
    assert!((m.base_speed - 150.3).abs() < 1e-9);
    let o = play(&m, &[(0.0, Hellfire)], 1.0);
    close(per_hit(&o, src::Hellfire) * 1.05f64.powi(4), 158058.0, 0.015);
    close(per_hit(&o, src::Vitality), 7712.0, 0.015);
}
#[test]
fn consumables_match_the_log() {
    let none = with(FULL, &[("battle_enhance_scroll", "false")]).unwrap();
    let gain = |c: &[(f64, Skill)]| {
        let mut c = c.to_vec();
        c.push((2.0, FlameArrow));
        per_hit(&play(&model(), &c, 3.0), src::FlameArrow) / per_hit(&play(&none, &c, 3.0), src::FlameArrow)
    };
    close(gain(&[]), 1.0 + 0.10 / 2.255, 1e-9);
    close(gain(&[(0.0, Wish)]), 1.046, 0.004);
    close(gain(&[(0.0, Wish), (0.2, ElementEnhancement)]), 1.042, 0.004);
    let no_shard = with(FULL, &[("power_shard", "false")]).unwrap();
    let c = [(0.0, FlameArrow), (0.6, Blaze)];
    let (a, b) = (play(&model(), &c, 5.0), play(&no_shard, &c, 5.0));
    close(per_hit(&a, src::Blaze) / per_hit(&b, src::Blaze), 1.079, 0.003);
    close(per_hit(&a, src::BlazeDelayed), per_hit(&b, src::BlazeDelayed), 1e-9);
}
#[test]
fn wish_without_its_attack_specialisation() {
    // On the training dummy, no consumables: 1.158 times.
    let m = with(BARE, &[("wish", "[3, 4, 5]")]).unwrap();
    let hit = |c: &[(f64, Skill)]| per_hit(&play(&m, c, 3.0), src::FlameArrow);
    close(hit(&[(0.0, Wish), (1.0, FlameArrow)]) / hit(&[(1.0, FlameArrow)]), 1.158, 0.007);
}
#[test]
fn the_dummy_refills_and_blocks_vitality() {
    // Measured on the training dummy. The burn leaves the dummy at 51% HP, so Vitality
    // Evaporation works on the first cast and not on the next two. Ticks come in threes that
    // add up to the dummy's HP.
    let m = with(BARE, &[("hellfire", "[2, 4, 5]")]).unwrap();
    let casts = [(0.0, Hellfire), (25.7, Hellfire), (51.4, Hellfire)];
    let o = Sim::new(&m, Options { dummy: true, ..opt(65.0) }, 1).replay(&casts);
    assert_eq!(o.hits[src::HellfireBurn], 30);
    let burn = o.neutral[src::HellfireBurn];
    let full = 3.0 * (3.0 * 26598.0 + hit(3.0 * 4.4105 * 0.0502, 3.0 * 6721.0 * 0.0502, 1.0));
    close(burn, full, 0.001);
    // Now and then the dummy refills between Hellfire's two hits, which gives one more.
    let n: u32 = (0..200).map(|s| Sim::new(&m, Options { dummy: true, ..opt(65.0) }, s).replay(&casts).hits[src::Vitality]).sum();
    assert!((200..300).contains(&n), "{n}");
    let real = Sim::new(&m, opt(65.0), 1).replay(&casts);
    assert_eq!(real.hits[src::Vitality], 3);
}
#[test]
fn real_stats_give_the_measured_conversion() {
    close(plain(), 2.78, 0.002);
}
#[test]
fn hellfire_burn_locks_buffs_and_ignores_overheated() {
    // On the training dummy, Wish 3, 4, 5, no consumables. Ticks of 12,968 plain,
    // 12,922 and 13,030 from Overheated Hellfires, 13,060 throughout when Wish came up just after
    // the cast, and 15,008 throughout when it was up at the cast and ended before the last tick.
    let m = with(FULL, &[("hellfire", "[2, 4, 5]")]).unwrap();
    let tick = |c: &[(f64, Skill)], end: f64| per_hit(&play(&m, c, end), src::HellfireBurn);
    let plain = tick(&[(0.0, Hellfire)], 15.0);
    close(tick(&[(0.0, Hellfire), (6.0, Hellfire)], 20.0), plain, 1e-9);
    close(tick(&[(0.0, Hellfire), (0.4, Wish)], 15.0), plain, 1e-9);
    assert!(tick(&[(0.0, Wish), (15.0, Hellfire)], 30.0) > 1.2 * plain);
}
#[test]
fn partial_hellfires() {
    // On the training dummy, no consumables, Multi-Hit taken out: level 1 one hit of
    // 86,100 and ticks of 4,320, level 2 one hit of 121,500 and ticks of 6,090.
    let m = with(BARE, &[("hellfire", "[2, 4, 5]")]).unwrap();
    for (s, hit, tick) in [(HellfireOne, 86100.0, 4320.0), (HellfireTwo, 121500.0, 6090.0)] {
        let o = play(&m, &[(0.0, s)], 15.0);
        assert_eq!(o.hits[src::Hellfire], 1);
        close(per_hit(&o, src::Hellfire), hit, 0.015);
        close(per_hit(&o, src::HellfireBurn), tick, 0.015);
    }
    // A tap still grants Overheated, and all three share one cooldown.
    let o = play(&m, &[(0.0, HellfireOne), (6.0, Hellfire)], 10.0);
    assert_eq!(o.log.iter().map(|x| x.2 == Some(buff::Overheated)).collect::<Vec<_>>(), [false, true]);
    assert_eq!(o.warnings.len(), 1);
}
#[test]
fn ice_chain_matches_its_dummy_test() {
    // On the training dummy, level 14, no shard or Battle Enhance, Winter's Fragments up: 18,978 and 21,228 before crit and Multi-Hit.
    let m = load(BARE);
    let o = play(&m, &[(0.0, WintersShackles), (1.0, IceChain), (1.8, ColdWave)], 3.0);
    close(per_hit(&o, src::IceChain), 18978.0, 0.01);
    close(per_hit(&o, src::ColdWave), 21228.0, 0.01);
}
#[test]
fn frost_opens_nothing_on_an_immune_target() {
    // On the training dummy: three Frosts of about 17,080, and Frost Burst never lit up.
    let m = load(BARE);
    // The page's numbers give 1.0% less, and are kept: three casts, and the tooltip agrees with the page.
    close(per_hit(&play(&m, &[(0.0, Frost)], 1.0), src::Frost), 0.9896 * 17080.0, 0.001);
    let r = parse("t", "opener:\nfrost\npriority:\nfrost_burst").unwrap();
    let bursts: u32 = (0..200).map(|i| Sim::new(&m, opt(4.0), i).run(&r).casts[FrostBurst]).sum();
    // Only Frost's own 7% chance is left.
    assert!(bursts > 3 && bursts < 30, "{bursts}");
}
#[test]
fn one_trigger_covers_two_frost_bursts() {
    // On the training dummy: four times Frost Burst, Frost, Frost Burst inside one 3 s trigger, 29,400 each.
    let m = load(BARE);
    let o = play(&m, &[(0.0, FrostBurst), (0.45, Frost), (0.9, FrostBurst)], 2.0);
    assert!(o.warnings.is_empty(), "{:?}", o.warnings);
    close(per_hit(&o, src::FrostBurst), 29400.0, 0.006);
}
#[test]
fn bombardment_and_smite_match_the_dummy() {
    // On the training dummy, no consumables, both level 20: Bombardment 33,250, then Flame Arrow at 1.125 times
    // its usual damage for 5 s. Glacial Smite 51,850.
    let m = with(BARE, &[("stigmas", "['element_enhancement', 'assault_bombardment', 'fire_wall', 'delayed_explosion', 'glacial_smite']")]).unwrap();
    let o = play(&m, &[(0.0, AssaultBombardment), (1.0, FlameArrow)], 2.0);
    close(per_hit(&o, src::Bombardment), 33250.0, 0.01);
    close(per_hit(&o, src::FlameArrow) / per_hit(&play(&m, &[(1.0, FlameArrow)], 2.0), src::FlameArrow), 1.125, 0.007);
    // The page's numbers give 1.35% more, and are kept: four casts, and the tooltip agrees with the page.
    close(per_hit(&play(&m, &[(0.0, GlacialSmite)], 1.0), src::GlacialSmite), 1.0135 * 51850.0, 0.001);
}
#[test]
fn the_guide_plays_like_the_guide() {
    // Its poster: Hellfires at about 2.6 and 7.7, 17 and 22.8, 31 and 37.8, 43.5 and 50, 57 and 63.7 s.
    let o = Sim::new(&model(), opt(64.0), 1).run(&rotation("double_hellfire_guide"));
    let h: Vec<_> = o.log.iter().filter(|x| x.1 == Hellfire).collect();
    assert_eq!(h.len(), 10);
    for (x, big) in h.iter().zip([false, true].iter().cycle()) {
        assert_eq!(x.2.is_some(), *big);
    }
    for (x, t) in h.iter().zip([2.6, 7.7, 17.0, 22.8, 31.0, 37.8, 43.5, 50.0, 57.0, 63.7]) {
        // Perfect play gains a little on a real pull each time.
        assert!((x.0 - t).abs() < 5.0, "{} {t}", x.0);
    }
}
#[test]
fn combat_speed_does_not_shorten_bombardment() {
    let m = with(FULL, &[("stigmas", "['element_enhancement', 'cold_storm', 'fire_wall', 'delayed_explosion', 'assault_bombardment']")]).unwrap();
    let wish = parse("t", "opener:\nwish\nassault_bombardment\npriority:\nflame_arrow_chain").unwrap();
    let gaps: Vec<f64> = (0..200)
        .map(|i| {
            let o = Sim::new(&m, opt(4.0), i).run(&wish);
            o.log[2].0 - o.log[1].0
        })
        .collect();
    close(gaps.iter().sum::<f64>() / 200.0, 0.66, 0.02);
}
#[test]
fn ice_chain_alternates_with_flame_arrow_like_the_held_buttons() {
    // On the training dummy: 0.10 s after a Flame Arrow step, then 0.80 or 0.60 s, at 150.3% speed.
    let t = "ice_chain if not (ice_chain.last or cold_wave.last)\nflame_arrow_chain";
    let m = with(FULL, &[("combat_speed_scroll", "0.0")]).unwrap();
    let o = Sim::new(&m, opt(60.0), 1).run(&parse("t", t).unwrap());
    let s: Vec<_> = o.log.iter().map(|x| x.1).skip_while(|x| *x != FlameArrow).take(4).collect();
    assert_eq!(s, [FlameArrow, ColdWave, Burst, IceChain]);
    // One of each pair takes 0.90 and 0.70 s: 1.6 s for four casts.
    close(60.0 / o.log.len() as f64, 0.4, 0.03);
}
#[test]
fn ice_chain_takes_a_second_off_shackles() {
    let count = |spec: &str| {
        let m = with(FULL, &[("ice_chain", spec)]).unwrap();
        Sim::new(&m, opt(120.0), 1).run(&parse("t", "winters_shackles\nice_chain").unwrap()).casts[WintersShackles]
    };
    assert!(count("[2, 4]") > count("[2, 3]"));
}
/// The only test that looks at the files you edit.
#[test]
fn every_shipped_file_loads() {
    let files = |folder: &str| std::fs::read_dir(root(folder)).unwrap().map(|f| f.unwrap().path()).filter(|p| p.is_file()).collect::<Vec<_>>();
    let text = |file: &str| std::fs::read_to_string(root(file)).unwrap();
    for folder in ["data", "tests/fixtures/data"] {
        GameData::parse(sorcerer::class(), &text(&format!("{folder}/game.toml")), &text(&format!("{folder}/sorcerer/skills.toml")), &text(&format!("{folder}/sorcerer/timing.toml"))).unwrap_or_else(|e| panic!("{folder}: {e}"));
    }
    let data = Library::built_in();
    for p in files("characters") {
        config::load(&p, &data, None).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    }
    for p in files("rotations") {
        crate::rotation::load(&data, &p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    }
    let m = config::load(&root("characters/example_sorcerer.toml"), &data, None).unwrap();
    assert!(m.spec(Hellfire, 3) && !m.spec(Hellfire, 4));
}
#[test]
fn the_clock_can_start_at_the_first_hit() {
    let m = model();
    let r = parse("t", "opener:\nhellfire\npriority:\nflame_arrow_chain").unwrap();
    let run = |from_hit| Sim::new(&m, Options { from_hit, ..opt(10.0) }, 1).run(&r);
    let (a, b) = (run(false), run(true));
    let last = |o: &Outcome| o.log.last().unwrap().0;
    // Hellfire lands about 1.1 s in, so there is that much more time to cast.
    assert!(last(&b) - last(&a) > 0.7 && last(&b) < 13.0);
    assert!(b.damage > a.damage);
}
/// The multipliers of the patch notes, on the same character.
#[test]
fn the_patch_of_dec_23() {
    let c = Character::parse(&fixture(&format!("{FULL}.toml"))).unwrap();
    let new = Model::new(&c, &Library::with(&root("data")).unwrap().data("sorcerer").unwrap()).unwrap();
    let old = Model::new(&c, &Library::with(&root("tests/fixtures/data")).unwrap().data("sorcerer").unwrap()).unwrap();
    // The same dummy for both: the frozen numbers have an older fit of what it takes off.
    let old = Model { g: new.g.clone(), ..old };
    for (k, src, change) in [
        (Hellfire, src::Hellfire, 0.8),
        (BittercoldWind, src::Bittercold, 0.8),
        (Frost, src::Frost, 1.2),
        (DelayedExplosion, src::DelayedExplosion, 1.1),
        (FlameArrow, src::FlameArrow, 1.05),
        (Burst, src::Burst, 1.05),
        (Pyroclasm, src::Pyroclasm, 1.05),
        (Blaze, src::Blaze, 1.0),
        (Firestorm, src::Firestorm, 1.0),
        (FrostBurst, src::FrostBurst, 1.0),
    ] {
        let hit = |m: &Model| per_hit(&play(m, &[(0.0, k)], 8.0), src);
        close(hit(&new) / hit(&old), change, 1e-9);
    }
    close(new.effects["hellfire_burn"].tick_hit.flat / old.effects["hellfire_burn"].tick_hit.flat, 0.8, 1e-9);
}
#[test]
fn stigmas_at_level_10() {
    // The sixth stigma only goes to level 10. Tooltips of Dec 23, one target: Smite about 17,871, Divine Burst 13,052 to 13,232.
    let at = |name: &str, level: &str| with(BARE, &[("stigmas", &format!("['{name}']")), (name, level)]).unwrap();
    for (k, tip) in [(GlacialSmite, 17871.0), (DivineBurst, 13142.0)] {
        close(at(&sorcerer::class().skills[k].name, "10").skills[k].hit.with(5604.4), tip, 0.003);
    }
    let hit = |level: &str| per_hit(&play(&at("glacial_smite", level), &[(0.0, GlacialSmite)], 1.0), src::GlacialSmite);
    assert!(hit("10") < 0.96 * hit("20"));
    let m = at("divine_burst", "10");
    let o = play(&m, &[(0.0, DivineBurst)], 1.0);
    assert!(o.warnings.is_empty() && o.hits[src::DivineBurst] == 1, "{:?}", o.warnings);
}
