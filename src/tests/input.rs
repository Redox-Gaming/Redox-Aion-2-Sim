//! What happens with files that are wrong, and that the message says what to do.
use super::{parse, parse_casts, fixture, load, rotation, with, BARE, FULL};
use crate::compare::{unmet, compare, notes, one_fight, replay, Settings};
use crate::config::{GameData, Model};
use crate::rotation::Rotation;
use crate::classes::sorcerer::{self, skill};

fn refused(text: &str) -> String {
    parse("t", text).err().unwrap_or_else(|| panic!("accepted: {text}"))
}
fn bad_stat(key: &str, value: &str) -> String {
    with(BARE, &[(key, value)]).err().unwrap_or_else(|| panic!("accepted: {key} = {value}"))
}
fn quick() -> Settings {
    Settings { fights: 3, time: 5.0, ..Default::default() }
}

#[test]
fn stats_have_limits() {
    // Each of the first three never ended and filled the memory; the fourth crashed.
    for (key, value, limits) in [
        ("combat_speed", "-160.3", "between 0 and 1000"),
        ("combat_speed", "inf", "between 0 and 1000"),
        ("combat_speed", "1e9", "between 0 and 1000"),
        ("max_mp", "-1.0", "between 1 and 1000000"),
        ("max_mp", "0.0", "between 1 and 1000000"),
        ("combat_speed_scroll", "nan", "between 0 and 1000"),
        ("double", "100.1", "between 0 and 100"),
        ("perfect", "101.0", "between 0 and 100"),
        ("multi_hit", "-1.0", "between 0 and 100"),
        ("cooldown_reduction", "100.5", "between 0 and 100"),
        ("mp_cost_reduction", "200.0", "between 0 and 100"),
        ("attack", "1000001.0", "between 0 and 1000000"),
        ("front_attack", "-0.1", "between 0 and 1000000"),
        ("mp_regen", "nan", "between 0 and 1000000"),
    ] {
        let e = bad_stat(key, value);
        let shown = value.parse::<f64>().unwrap().to_string();
        assert!(e.contains(&format!("{key} = {shown}")) && e.contains(limits), "{e}");
    }
    let e = with(BARE, &[("combat_speed", "900.0"), ("combat_speed_scroll", "200.0")]).err().unwrap();
    assert!(e.contains("combat_speed + consumables.combat_speed_scroll = 1100"), "{e}");
    // The limits themselves are fine, and a fight at them ends.
    let m = with(BARE, &[("combat_speed", "1000.0"), ("cooldown_reduction", "100.0"), ("max_mp", "1.0")]).unwrap();
    compare(&quick(), &[m], &[rotation("double_hellfire")]).unwrap();
}
#[test]
fn shares_instead_of_percent_get_a_note() {
    let m = with(BARE, &[("double", "0.292"), ("critical_hit", "50.0"), ("perfect", "0.0"), ("multi_hit", "1.0")]).unwrap();
    assert_eq!(m.notes.len(), 2, "{:?}", m.notes);
    assert!(m.notes[0].contains("double = 0.292 means 0.292%, did you mean 29.2?"), "{}", m.notes[0]);
    assert!(m.notes[1].contains("critical_hit = 50 means 5%"), "{}", m.notes[1]);
    assert!(load(BARE).notes.is_empty());
}
#[test]
fn game_data_is_checked() {
    let (game, skills, timing) = (fixture("data/game.toml"), fixture("data/sorcerer/skills.toml"), fixture("data/sorcerer/timing.toml"));
    let e = |from: &str, to: &str| {
        assert!(game.contains(from) || skills.contains(from) || timing.contains(from), "{from}");
        GameData::parse(sorcerer::class(), &game.replace(from, to), &skills.replace(from, to), &timing.replace(from, to)).err().unwrap_or_else(|| panic!("accepted: {to}"))
    };
    for (from, to, says) in [
        ("ratio = 63.0", "ratio = nan", "skills.toml: skills.flame_arrow.ratio = NaN: must be between"),
        ("duration = 10.0", "duration = 1e9", "duration = 1000000000: must be between"),
        ("dummy_refill_every = 0.5", "dummy_refill_every = 0.0", "game.toml dummy_refill_every = 0: must be between 0.01"),
        ("reference_speed = 175.33", "reference_speed = 0.0", "timing.toml reference_speed = 0: must be between 1"),
        ("chain = 0.346", "chain = 0.0", "timing.toml [gap.flame_arrow] chain = 0: must be between 0.01"),
        ("chain = 0.346", "chian = 0.346", "timing.toml [gap.flame_arrow]: unknown skill chian"),
        ("jitter = 0.05", "jitter = 0.5", "timing.toml jitter = 0.5: must be between 0 and 0.4"),
        ("charge = 1.5", "charge = -1.5", "skills.toml [skills.hellfire] charge = -1.5: must be between 0"),
        ("wish_speed = 10.0", "wish_speed = -200.0", "skills.toml wish_speed = -200: must be between 0"),
        ("[skills.blaze]", "[skills.blase]", "skills.toml has no [skills.blaze]"),
        ("[gap.blaze]", "[gap.blase]", "timing.toml has no [gap.blaze]"),
        ("crit_cap = 50.0", "crit_cup = 50.0", "game.toml:\n"),
    ] {
        let x = e(from, to);
        assert!(x.contains(says), "{x}");
    }
}
#[test]
fn conditions_must_be_yes_or_no() {
    for (cond, says) in [
        ("3", "'3' is a number, not a yes/no condition; did you forget to compare it, as in `time < 3`?"),
        ("wish.cooldown", "as in `wish.cooldown < 3`?"),
        ("wish.up and 3", "'3' is a number"),
        ("not mp", "'mp' is a number"),
        ("time + 1 or wish.up", "'time + 1' is a number"),
        ("wish.up == 1", "'wish.up' is yes or no, not a number; write `wish.up` or `not wish.up`"),
        ("time < hellfire.ready", "write `hellfire.ready`"),
        ("blaze.last + 1 > 0", "write `blaze.last`"),
        ("-wish.up > 0", "write `wish.up`"),
        ("(time < 3) > 0", "'time < 3' is yes or no"),
        ("wish.up and (blaze.cooldown * 2)", "'blaze.cooldown * 2' is a number"),
    ] {
        let e = refused(&format!("blaze if {cond}"));
        assert!(e.starts_with("line 1: ") && e.contains(says), "{cond}: {e}");
    }
    for cond in ["not (wish.up or time < 3) and -mp + 5 <= 2 * chain", "hellfire.ready", "(((wish.up)))", "not not wish.up"] {
        assert!(parse("t", &format!("blaze if {cond}")).is_ok(), "{cond}");
    }
}
#[test]
fn long_conditions_are_refused_quickly() {
    // Deep brackets used up the stack, and long lines took time that grew with their square.
    for cond in ["(".repeat(200_000), "-".repeat(200_000), "wish.up and ".repeat(50_000)] {
        assert!(refused(&format!("blaze if {cond}")).contains("at most 200"));
    }
    // As deep as allowed: 99 brackets either way around two words.
    let deep = format!("blaze if {}not wish.up{}", "(".repeat(99), ")".repeat(99));
    assert!(parse("t", &deep).is_ok());
    assert!(parse("t", &deep.replace("not", "not not")).is_err());
}
#[test]
fn every_bad_line_is_listed_in_plain_words() {
    let e = refused("opener:\nwish if time < 3\nhellfier\npriority:\nblaze\nwait\nhellfire if wish.up up\nblaze if nope.up\nblaze if nope.cooldown < 1\nblaze if wish\nwish when mp < 3\nblaze if (time < 3 < 4\nblaze if time < )\nblaze if");
    let l: Vec<&str> = e.lines().collect();
    for (line, says) in l.iter().zip([
        "line 2: opener lines take no condition",
        "line 3: unknown skill hellfier; use one of flame_arrow, firestorm, ",
        "line 6: wait needs a condition",
        "line 7: unexpected 'up' after the condition",
        "line 8: nope.up: nope is not a buff or debuff; use one of element_enhancement, wish, ",
        "line 9: nope.cooldown: nope is not a skill; use one of flame_arrow, burst, ",
        "line 10: unknown name wish; use time, ",
        "line 11: only `if` and a condition can follow wish",
        "line 12: comparisons cannot be chained",
        "line 13: unexpected ')'",
        "line 14: the condition ends too early",
    ]) {
        assert!(line.starts_with(says), "{line}");
    }
    assert_eq!(l.len(), 11);
    assert!(refused("blaze if mp < 3 $").contains("unexpected '$'"));
    assert_eq!(refused("opener:\nwish"), "no priority lines");
    assert!(bad_stat("stigmas", "['wish']").contains("unknown stigma wish; use up to 6 of element_enhancement, cold_storm"));
}
#[test]
fn six_stigmas_fit() {
    let six = "'element_enhancement', 'cold_storm', 'fire_wall', 'delayed_explosion', 'glacial_smite', 'steel_barrier'";
    let m = with(BARE, &[("stigmas", &format!("[{six}]"))]).unwrap();
    assert!(m.equipped[skill::SteelBarrier] && !m.equipped[skill::AssaultBombardment]);
    assert_eq!(bad_stat("stigmas", &format!("[{six}, 'assault_bombardment']")), "7 stigmas, at most 6 fit");
}
#[test]
fn if_may_be_followed_by_any_space_or_a_bracket() {
    for l in ["blaze if(time < 3)", "blaze\tif\ttime < 3", "blaze   if   time < 3", "blaze if\u{a0}time < 3"] {
        assert!(parse("t", l).unwrap().list[0].cond.is_some(), "{l:?}");
    }
    assert!(parse("t", "blaze iffy").is_err());
}
#[test]
fn a_line_can_be_marked_by_hand() {
    for (l, by_hand, cond) in [
        ("blaze", false, false),
        ("blaze if time < 3", false, true),
        ("blaze by hand", true, false),
        ("blaze  by\thand  if(time < 3)   # quick", true, true),
        ("flame_arrow_chain by hand", true, false),
    ] {
        let r = parse("t", l).unwrap();
        assert_eq!((r.list[0].by_hand, r.list[0].cond.is_some(), r.by_hand()), (by_hand, cond, by_hand), "{l}");
    }
    for (text, says) in [
        ("blaze by", "only `if` and a condition can follow blaze, or `by hand` before them"),
        ("blaze by hands", "only `if`"),
        ("blaze by hand time < 3", "only `if`"),
        ("blaze by hand if", "the condition ends too early"),
        ("blaze if time < 3 by hand", "`by hand` goes before the condition: `blaze by hand if ...`"),
        ("wait by hand if time < 3", "wait presses nothing"),
        ("opener:\nblaze by hand\npriority:\nwish", "opener lines take no `by hand`"),
    ] {
        assert!(refused(text).contains(says), "{text}: {}", refused(text));
    }
}
#[test]
fn a_condition_about_a_missing_stigma_gets_a_note() {
    // This build has neither Glacial Smite nor Winter's Illusion; the rotation can do without the second.
    let r = parse("t", "optional:\nwinters_illusion\npriority:\nblaze if glacial_smite.cooldown > 3 or assault_bombardment.up\nwish if cold_storm.up or winters_illusion.ready").unwrap();
    let n = notes(&load(FULL), &r);
    assert_eq!(n.len(), 2, "{n:?}");
    assert!(n[0].contains("glacial_smite") && n[1].contains("assault_bombardment"), "{n:?}");
}
#[test]
fn casts_files_are_checked() {
    let e = parse_casts("1 wish\n-1 wish\nnan wish\ninf wish\nx wish\n2 wihs\n3").err().unwrap();
    assert_eq!(e.lines().count(), 6);
    assert!(e.contains("line 2: -1 is not a time") && e.contains("line 6: unknown skill wihs; use one of flame_arrow, burst"), "{e}");
    assert_eq!(parse_casts("# nothing\n\n").err().unwrap(), "no casts");
    let s = replay(&quick(), &load(BARE), &parse_casts("1 wish\n4.9 blaze\n5 blaze\n6 wish").unwrap());
    assert_eq!(s.warnings, ["2 casts after the end were ignored"]);
}
#[test]
fn settings_have_limits() {
    let set = |f: fn(&mut Settings)| {
        let mut s = quick();
        f(&mut s);
        s.check().err().unwrap()
    };
    assert_eq!(set(|s| s.fights = 0), "fights 0: must be from 1 to 1,000,000");
    assert!(set(|s| s.fights = 1_000_001).contains("from 1 to 1,000,000"));
    assert!(set(|s| s.time = f64::NAN).starts_with("time NaN: must be more than 0"));
    assert!(set(|s| s.time = 0.0).starts_with("time 0:") && set(|s| s.time = 3601.0).starts_with("time 3601:"));
    assert!(set(|s| s.vary = 99.5).starts_with("vary 99.5:") && set(|s| s.end_hp = -1.0).starts_with("end-hp -1:"));
    // Somebody who means milliseconds.
    assert!(set(|s| s.late = 300.0).starts_with("late 300: must be from 0 to 5 seconds") && set(|s| s.late = f64::NAN).starts_with("late NaN"));
}
#[test]
fn the_same_name_twice_gets_the_file() {
    let r = |file: &str| parse(file, "name: Mine\nflame_arrow_chain").unwrap();
    let other = Rotation { name: "Other".into(), ..r("c") };
    let m = |file: &str| Model { file: file.into(), ..load(BARE) };
    let names = |m: &[Model], r: &[Rotation]| {
        let mut n: Vec<_> = compare(&quick(), m, r).unwrap().into_iter().map(|x| x.name).collect();
        n.sort();
        n
    };
    assert_eq!(names(&[m("x")], &[r("a"), r("b"), other]), ["Mine (a)", "Mine (b)", "Other"]);
    assert_eq!(names(&[m("x"), m("y")], &[r("a")]), ["Reference, no consumables (x) | Mine", "Reference, no consumables (y) | Mine"]);
}
#[test]
fn what_cannot_be_worked_out_is_left_open() {
    let nothing = parse("nothing", "steel_barrier").unwrap();
    let rows = compare(&quick(), &[load(BARE)], &[nothing, rotation("double_hellfire")]).unwrap();
    assert_eq!((rows[0].gain, rows[0].margin), (None, None));
    assert!(rows[0].spread.is_some() && rows[0].summary.warnings.is_empty());
    assert_eq!((rows[1].dps, rows[1].spread), (0.0, None));
    assert_eq!(rows[1].summary.warnings, ["does no damage at all"]);
    // One fight says nothing about how much fights vary.
    let one = Settings { fights: 1, ..quick() };
    let rows = compare(&one, &[load(BARE)], &[rotation("double_hellfire"), parse("t", "flame_arrow_chain").unwrap()]).unwrap();
    for r in &rows {
        assert_eq!((r.spread, r.margin), (None, None));
    }
    assert!(rows.iter().any(|r| r.gain.is_some()));
}
#[test]
fn builds_that_do_not_fit_are_refused_before_any_fight() {
    let long = Settings { fights: 1_000_000, ..Default::default() };
    let r = [rotation("double_hellfire"), parse("smite", "glacial_smite").unwrap()];
    let e = compare(&long, &[load(BARE)], &r).err().unwrap();
    assert!(e.contains("Reference, no consumables cannot use smite. Missing: the stigma Glacial Smite"), "{e}");
    assert!(one_fight(&long, &load(BARE), &r[1]).is_err());
    assert!(!load(BARE).equipped[skill::GlacialSmite]);
}
#[test]
fn a_rotation_says_what_it_requires() {
    let rot = |head: &str| parse("t", &format!("{head}\npriority:\nflame_arrow_chain")).unwrap();
    let lacks = |changes: &[(&str, &str)], head: &str| unmet(&with(BARE, changes).unwrap(), &rot(head));
    // The build has Firestorm 16 with specialisations 4 and 5, and Fire Wall 20, but no Glacial Smite.
    assert_eq!(lacks(&[], "requires:\nfirestorm level 16 spec 4 5\nfire_wall level 20\nflame_arrow_chain"), Vec::<String>::new());
    assert_eq!(
        lacks(&[], "requires:\nfirestorm spec 2 4 level 17   # both\nglacial_smite level 10\nfire_wall level 21"),
        ["the stigma Glacial Smite", "Firestorm level 17 (it is 16)", "Firestorm specialisation 2", "Fire Wall level 21 (it is 20)"]
    );
    // What it casts is required without saying so, unless it is optional.
    let cast = |head: &str| lacks(&[], &format!("{head}\nopener:\nglacial_smite\npriority:\nwinters_illusion"));
    assert_eq!(cast(""), ["the stigma Glacial Smite", "Winter's Shackles specialisation 4, for Winter's Illusion"]);
    assert_eq!(cast("optional:\nwinters_illusion\nglacial_smite"), Vec::<String>::new());
    assert_eq!(lacks(&[("winters_shackles", "[3, 4, 5]")], "priority:\nwinters_illusion"), Vec::<String>::new());
}
#[test]
fn bad_requirements_are_errors() {
    for (line, want) in [
        ("requires:\nglacial_smit", "unknown skill glacial_smit"),
        ("requires:\nglacial_smite spec 4", "is a stigma; its bonuses come with its level"),
        ("requires:\npyroclasm spec 5", "pyroclasm comes with flame_arrow; name that one"),
        ("requires:\nfirestorm spec", "spec needs numbers"),
        ("requires:\nfirestorm spec 6", "6 is not a specialisation from 1 to 5"),
        ("requires:\nfirestorm level", "level needs a number"),
        ("requires:\nfirestorm 4", "unexpected 4; write `firestorm level 16` or `firestorm spec 4 5`"),
        ("requires:\nfire_wall\noptional:\nfire_wall", "fire_wall is both required and optional"),
        ("optional:\nfire_wall if wish.up", "unknown skill fire_wall if wish.up"),
    ] {
        let e = parse("t", &format!("{line}\npriority:\nflame_arrow_chain")).err().unwrap();
        assert!(e.contains(want), "{line}: {e}");
    }
}
