//! The program from the outside: its options, its errors, and the output tools/*.py read.
use std::path::PathBuf;
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_aion2-sim");
const FULL: &str = "tests/fixtures/reference_multihit_hellfire.toml";
const GUIDE: &str = "tests/fixtures/double_hellfire_guide.txt";
const TAIL: [&str; 6] = ["--data", "tests/fixtures/data", "-n", "2", "-t", "10"];

/// Exit code, output and errors.
fn sim(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(EXE).args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}
/// Runs what must fail and gives the message.
fn error(args: &[&str]) -> String {
    let (code, out, e) = sim(args);
    assert_eq!((code, out.as_str()), (1, ""), "{args:?}: {e}");
    e
}
/// A file for one test, with this in it.
fn file(name: &str, text: &str) -> String {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&p, text).unwrap();
    p.to_str().unwrap().into()
}

#[test]
fn every_bad_option_has_its_own_message() {
    for (args, says) in [
        (&["run"][..], "give at least one rotation with -r"),
        (&["run", GUIDE], "put -r before each rotation"),
        (&["run", "-r", GUIDE, GUIDE], "put -r before each rotation"),
        (&["timeline", GUIDE], "put -r before each rotation"),
        (&["timeline", "-r", GUIDE, "-r", GUIDE], "timeline takes one rotation and one character"),
        (&["timeline", "-r", GUIDE, "-c", FULL, "-c", FULL], "timeline takes one rotation and one character"),
        (&["replay", "x", "-c", FULL, "-c", FULL], "replay takes one casts file and one character"),
        (&["replay", "x", "-r", GUIDE], "takes no rotation"),
        (&["replay", "x", "y"], "unexpected y"),
        (&["replay"], "give a casts file"),
        (&["run", "-r", GUIDE, "-n", "0"], "fights 0: must be from 1 to 1,000,000"),
        (&["run", "-r", GUIDE, "-n", "2000000"], "fights 2000000: must be from 1 to 1,000,000"),
        (&["run", "-r", GUIDE, "-n", "x"], "-n: x is not a valid number"),
        (&["run", "-r", GUIDE, "-t", "inf"], "time inf:"),
        (&["run", "-r", GUIDE, "--vary", "100"], "vary 100:"),
        (&["run", "-r", GUIDE, "--end-hp", "101"], "end-hp 101:"),
        (&["run", "-r", GUIDE, "--late", "-0.1"], "late -0.1: must be from 0 to 5 seconds"),
        (&["replay", "x", "--late", "0.3"], "unknown option --late"),
        (&["run", "-r", GUIDE, "--dummy", "--end-hp", "50"], "--dummy has its own HP"),
        (&["run", "-r"], "-r needs a value"),
        (&["run", "--fast"], "unknown option --fast"),
        (&["run", "-r", GUIDE, "--position", "above"], "use front, back, side, or percent"),
        (&["run", "-r", GUIDE, "--position", "60/50"], "front and back together"),
        (&["run", "-r", GUIDE, "--target", "ludro"], "unknown target ludro; use one of ludra"),
        (&["run", "-r", GUIDE, "--target", "ludra", "--dummy"], "[target] boss = true"),
    ] {
        assert!(error(args).contains(says), "{args:?}: {}", error(args));
    }
    assert_eq!(sim(&["go"]).0, 2);
}
#[test]
fn help_works_everywhere() {
    for args in [&[][..], &["help"], &["--help"], &["-h"], &["run", "--help"], &["replay", "x", "-h"]] {
        let (code, out, _) = sim(args);
        assert!(code == 0 && out.starts_with("Redox Aion 2 Sim: compare"), "{args:?}");
    }
}
#[test]
fn errors_name_the_file_and_every_line() {
    let r = file("bad.txt", "blaze if 3\nblaze\nwihs\n");
    let e = error(&["run", "-r", &r]);
    assert!(e.contains(&format!("{r}: line 1: '3' is a number")) && e.contains(&format!("{r}: line 3: unknown skill wihs")), "{e}");
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FULL)).unwrap();
    let c = file("bad.toml", &text.replace("combat_speed = 50.3", "combat_speed = inf"));
    let e = error(&["run", "-r", GUIDE, "-c", &c]);
    assert!(e.contains(&format!("{c}: stats.combat_speed = inf")), "{e}");
    let casts = file("bad_casts.txt", "1 wish\nnan wish\n");
    assert!(error(&["replay", &casts]).contains(&format!("{casts}: line 2: nan is not a time")));
    let empty = file("empty.txt", "\n# nothing\n");
    assert!(error(&["replay", &empty]).contains(&format!("{empty}: no casts")));
}
#[test]
fn close_lands_sooner() {
    // Flame Arrow lands 0.50 s after the cast at range and 0.28 s next to the target.
    let casts = file("one_arrow.txt", "0 flame_arrow\n");
    let total = |more: &[&str]| sim(&[&["replay", &casts, "-c", FULL, "--data", "tests/fixtures/data", "-n", "1", "-t", "0.4"][..], more].concat()).1;
    assert!(total(&[]).starts_with("total\t0\n") && !total(&["--close"]).starts_with("total\t0\n"));
}
#[test]
fn an_invisible_mark_at_the_start_does_no_harm() {
    let r = file("mark.txt", "\u{feff}priority:\nflame_arrow_chain\n");
    let casts = file("mark_casts.txt", "\u{feff}0 wish\n1 flame_arrow\n");
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FULL)).unwrap();
    let c = file("mark.toml", &format!("\u{feff}{text}"));
    assert_eq!(sim(&[&["run", "-r", &r, "-c", &c][..], &TAIL].concat()).0, 0);
    assert_eq!(sim(&[&["replay", &casts, "-c", &c][..], &TAIL].concat()).0, 0);
}
/// Only casts go to the output of `timeline`, in the form the tools search for.
#[test]
fn timeline_keeps_notes_apart() {
    let r = file("notes.txt", "opener:\nblaze\npriority:\nflame_arrow_chain if not glacial_smite.ready\n");
    let (code, out, err) = sim(&[&["timeline", "-r", &r, "-c", FULL][..], &TAIL[..2], &["-t", "11"]].concat());
    assert_eq!(code, 0);
    assert!(err.contains("Note: a condition names glacial_smite") && err.contains("Warning: opener skipped blaze"), "{err}");
    assert!(out.lines().nth(1).unwrap().is_empty() && out.contains("  Flame Arrow\n"));
    for l in out.lines().skip(2) {
        let (t, name) = l.trim_start().split_once("  ").unwrap();
        assert!(t.parse::<f64>().is_ok() && !name.is_empty(), "{l}");
    }
}
#[test]
fn the_table_shows_a_dash_for_what_is_unknown() {
    let r = file("nothing.txt", "name: Nothing\nsteel_barrier\n");
    let (code, out, _) = sim(&[&["run", "-c", FULL, "-r", &r, "-r", GUIDE][..], &TAIL].concat());
    assert_eq!(code, 0);
    assert!(!out.contains("inf") && !out.contains("NaN"), "{out}");
    let row = |name: &str| out.lines().find(|l| l.starts_with(name)).unwrap().split_whitespace().rev().take(3).collect::<Vec<_>>();
    assert_eq!(row("Nothing"), ["-", "-", "-"]);
    assert_eq!(row("Double Hellfire guide")[1..], ["-", "-"]);
    assert!(out.contains("Warning, Nothing: does no damage at all"));
}
/// Game numbers are built in; --data reads others.
#[test]
fn works_in_any_folder() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let (r, c) = (root.join(GUIDE), root.join(FULL));
    let run = |more: &[&str]| {
        let args = ["run", "-r", r.to_str().unwrap(), "-c", c.to_str().unwrap(), "-n", "2"];
        let o = Command::new(EXE).args(args).args(more).current_dir(env!("CARGO_TARGET_TMPDIR")).output().unwrap();
        (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    };
    let data = root.join("data");
    assert_eq!(run(&[]).0, 0);
    assert_eq!(run(&[]), run(&["--data", data.to_str().unwrap()]));
    let (code, _, e) = run(&["--data", "nowhere"]);
    assert!(code == 1 && e.contains("nowhere") && e.contains("sorcerer/skills.toml"), "{e}");
}
/// What tools/*.py read instead of keeping lists of their own.
#[test]
fn list_names_everything_in_a_class() {
    let (code, out, _) = sim(&["list"]);
    assert_eq!((code, out.trim()), (0, "[{\"name\": \"sorcerer\", \"label\": \"Sorcerer\"}, {\"name\": \"cleric\", \"label\": \"Cleric\"}, {\"name\": \"chanter\", \"label\": \"Chanter\"}]"));
    let (code, out, _) = sim(&["list", "--class", "sorcerer"]);
    assert!(code == 0 && out.contains("{\"name\": \"hellfire_1\", \"label\": \"Hellfire, level 1\", \"stigma\": false, \"button\": \"hellfire\", \"level_of\": \"hellfire\"}"), "{out}");
    assert!(error(&["list", "--class", "wizard"]).contains("unknown class wizard; use one of sorcerer, cleric, chanter"));
    assert!(error(&["run", "--class", "sorcerer", "-r", GUIDE]).contains("unknown option --class"));
}
/// Somebody who gives no character sees at once that the numbers are not theirs, in any folder and for every class.
#[test]
fn without_a_character_the_example_of_the_class_plays_and_says_so() {
    for (class, chain, name) in [("sorcerer", "flame_arrow_chain", "Example Sorcerer"), ("cleric", "earths_retribution", "Example Cleric"), ("chanter", "onslaught_chain", "Example Chanter")] {
        let r = file(&format!("any_{class}.txt"), &format!("class: {class}\n{chain}\n"));
        let o = Command::new(EXE).args(["run", "-r", &r, "-n", "2"]).current_dir(env!("CARGO_TARGET_TMPDIR")).output().unwrap();
        let out = String::from_utf8(o.stdout).unwrap();
        assert!(out.contains(&format!("this is {name}, a made-up one. These are not your numbers")), "{out}");
        assert!(out.contains(&format!("{name} (")) && out.contains("against the training dummy that never dies, from the front, at range"), "{out}");
    }
}
#[test]
fn everything_missing_is_said_at_once() {
    let r = file("missing.txt", "flame_arrow_chain\n");
    let c = file("missing.toml", "class = \"sorcerer\"\n[stats]\nattack = 5000\ncritical_hit = 1500\n");
    let e = error(&["run", "-r", &r, "-c", &c]);
    assert!(e.contains("missing: name, levels, stigmas") && e.contains("missing in [stats]: crit_damage_boost, double, perfect") && e.contains("mp_cost_reduction"), "{e}");
    // The list is complete: taking out any one line of the example that is needed is said by name, never by the parser.
    let whole = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("characters/example_sorcerer.toml")).unwrap();
    let stats = whole.split("[stats]").nth(1).unwrap().split("[consumables]").next().unwrap();
    for l in stats.lines().filter(|l| l.contains(" = ")) {
        let c = file("one_less.toml", &whole.replacen(l, "", 1));
        let (code, _, e) = sim(&["run", "-r", &r, "-c", &c, "-n", "1", "-t", "5"]);
        let name = l.split(' ').next().unwrap();
        assert!(code == 0 || e.contains(&format!("missing in [stats]: {name}\n")) || e.contains("belong together"), "{name}: {e}");
    }
    let c = file("no_class.toml", &whole.replace("class = \"sorcerer\"", "").replace("blaze = 20", "bolt = 20"));
    assert!(error(&["run", "-r", &r, "-c", &c]).contains("it does not say its class, so it was read as a sorcerer"));
}
#[test]
fn stats_that_do_nothing_are_named() {
    let r = file("idle.txt", "flame_arrow_chain\n");
    let out = |more: &[&str]| sim(&[&["run", "-r", &r, "-n", "2"][..], more].concat()).1;
    assert!(out(&[]).contains("Critical Hit above 500 does nothing") && out(&[]).contains("Boss Attack and Boss Damage Boost do nothing"));
    let boss = out(&["--target", "ludra"]);
    assert!(!boss.contains("does nothing") && !boss.contains("do nothing") && boss.contains("against Eternal Ludra, hard mode"), "{boss}");
}
/// Whoever reads the result sees that hands were late, and where that did nothing.
#[test]
fn late_presses_are_said() {
    let (hand, held) = (file("hand.txt", "name: Hand\nblaze by hand\nflame_arrow_chain\n"), file("held.txt", "name: Held\nflame_arrow_chain\n"));
    let quick = ["-n", "2", "-t", "10"];
    let (code, out, _) = sim(&[&["run", "-r", &hand, "-r", &held, "--late", "0.3"][..], &quick].concat());
    assert!(code == 0 && out.contains("at range, what is pressed by hand comes 0.3 s late\n") && out.contains("Note, Held: --late changes nothing here") && !out.contains("Note, Hand"), "{out}");
    let sharp = sim(&[&["run", "-r", &hand, "-r", &held][..], &quick].concat()).1;
    assert!(sharp.contains("at range\n") && !sharp.contains("late"), "{sharp}");
    let (_, out, _) = sim(&["timeline", "-r", &hand, "--late", "0.3"]);
    assert!(out.lines().next().unwrap().ends_with("M damage, what is pressed by hand comes 0.3 s late"), "{out}");
    assert!(sim(&["timeline", "-r", &held, "--late", "0.3"]).2.contains("Note: --late changes nothing here"));
}
#[test]
fn it_tells_its_version() {
    assert_eq!(sim(&["--version"]).1.trim(), format!("Redox Aion 2 Sim {}", env!("CARGO_PKG_VERSION")));
}
/// The class that docs/ADDING_A_CLASS.md starts from, and that every word of a class.toml is explained there.
#[test]
fn the_class_template_runs_and_its_page_is_complete() {
    let t = "docs/class-template";
    let (code, out, e) = sim(&["run", "--data", t, "-c", &format!("{t}/character.toml"), "-r", &format!("{t}/rotation.txt"), "-n", "20"]);
    assert!(code == 0 && ["Slash", "Backhand", "Crusher", "Thorns", "War Cry"].iter().all(|x| out.contains(x)) && !out.contains("never cast"), "{out}{e}");
    let read = |p: &str| std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)).unwrap();
    let page = read("docs/ADDING_A_CLASS.md");
    let (class, rules) = (read("src/class.rs"), read("src/rules.rs"));
    // The fields of every struct that is one line of the file.
    for line in class.split("struct ").chain(rules.split("struct ")).filter(|x| x.split('{').next().unwrap().trim().ends_with("Line")) {
        let body = line.split("{\n").nth(1).unwrap().split("\n}").next().unwrap();
        for f in body.lines().map(str::trim).filter(|l| !l.starts_with('/') && !l.starts_with('#')) {
            let name = f.trim_start_matches("pub ").split(':').next().unwrap();
            let name = if name == "gets" { "for" } else { name };
            assert!(page.contains(&format!("`{name}")) || page.contains(&format!(" {name} = ")), "docs/ADDING_A_CLASS.md does not explain {name}");
        }
    }
}
/// Every stat a character file can have is on its page.
#[test]
fn the_page_on_characters_is_complete() {
    let read = |p: &str| std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)).unwrap();
    let (page, code) = (read("docs/CHARACTERS.md"), read("src/config.rs"));
    for part in ["pub struct Stats {", "pub struct Consumables {", "pub struct Target {"] {
        let body = code.split(part).nth(1).unwrap().split("\n}").next().unwrap();
        for l in body.lines().filter_map(|l| l.trim().strip_prefix("pub ")) {
            let name = l.split(':').next().unwrap();
            assert!(["label", "note"].contains(&name) || page.contains(name), "docs/CHARACTERS.md does not explain {name}");
        }
    }
}
/// Every rotation that comes with the program runs with the example of its class, and none of its lines is dead.
#[test]
fn every_rotation_fits_its_example() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for class in ["sorcerer", "cleric", "chanter"] {
        for f in std::fs::read_dir(root.join("rotations").join(class)).unwrap() {
            let f = f.unwrap().path();
            let text = std::fs::read_to_string(&f).unwrap();
            assert!(text.contains(&format!("\nclass: {class}")), "{f:?}");
            let (code, out, e) = sim(&["run", "-r", f.to_str().unwrap(), "-n", "20", "-t", "120"]);
            assert!(code == 0 && !out.contains("never cast"), "{f:?}: {out}{e}");
        }
    }
}
