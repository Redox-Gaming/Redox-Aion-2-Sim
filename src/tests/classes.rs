//! A class is what its file says. Tested with a made-up one, so that nothing of the Sorcerer can hide in the parts all classes share.
use crate::class::{Class, Element, Kind};
use crate::config::{Character, GameData, Model};
use crate::engine::{Options, Outcome, Sim};
use crate::rotation::{parse, Action};

const KNIGHT: &str = r#"
name = "knight"
label = "Knight"
passives = ["thick_skin"]
[[chains]]
name = "slashes"
steps = ["slash", "return_slash"]
window = 2.0
main = true
[[skills]]
name = "kick"
label = "Kick"
steps = [
  { land = "kick", after = "blow" },
  { burn = "bleed", after = "blow", spec = 1 },
  { open = "stomp", lasts = 2 },
]
unlocks = [
  { spec = 2, cooldown_add = -5 },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "slash"
label = "Slash"
steps = [{ land = "slash", after = "blow" }]
unlocks = [
  { spec = 1, no_damage = "nothing" },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "return_slash"
label = "Return Slash"
level_of = "slash"
steps = [{ land = "return_slash", after = "blow" }]
[[skills]]
name = "spin"
label = "Spin"
steps = [{ land = "spin", after = "blow" }, { land = "spin", after = "second_blow" }]
unlocks = [
  { spec = 1, charge_faster = 2, skills = ["spin", "short_spin"] },
  { spec = 2, no_damage = "nothing" },
  { spec = 3, no_damage = "nothing" },
  { spec = 4, no_damage = "nothing" },
  { spec = 5, no_damage = "nothing" },
]
[[skills]]
name = "short_spin"
label = "Short Spin"
button = "spin"
steps = [{ land = "spin", after = "blow" }]
[[skills]]
name = "stomp"
label = "Stomp"
level_of = "kick"
needs = { skill = "kick", spec = 3 }
opened = true
steps = [{ land = "stomp", after = "blow" }, { sooner = "kick", by = 1 }]
[[skills]]
name = "war_cry"
label = "War Cry"
stigma = true
steps = [{ give = "rage", after = "shout" }]
[[sources]]
name = "slash"
label = "Slash"
element = "physical"
kind = "own"
skill = "slash"
[[sources]]
name = "return_slash"
label = "Return Slash"
element = "physical"
kind = "own"
skill = "return_slash"
[[sources]]
name = "kick"
label = "Kick"
element = "physical"
kind = "own"
skill = "kick"
[[sources]]
name = "stomp"
label = "Stomp"
element = "earth"
kind = "own"
skill = "stomp"
[[sources]]
name = "spin"
label = "Spin"
element = "physical"
kind = "own"
skill = "spin"
[[sources]]
name = "thorns"
label = "Thorns"
element = "physical"
kind = "triggered"
passive = "thick_skin"
[[sources]]
name = "bleed"
label = "Bleeding"
element = "physical"
kind = "burn"
share_of = "kick"
burns_as = "bleed"
[[buffs]]
name = "rage"
label = "Rage"
from = "war_cry"
show = true
[[procs]]
name = "thorns"
level = 1
of = "thick_skin"
except = ["spin"]
every = "thorns.interval"
then = [{ land = "thorns" }]
[[mods]]
during = "rage"
attack = "rage_attack"
[[mods]]
during = "rage"
element = "earth"
element_boost = 10
"#;
/// Every level is worth the same, so that sums can be done by hand.
fn numbers() -> String {
    let skill = |name: &str, max: usize, ratio: f64, rest: &str| format!("[skills.{name}]\nratio = {ratio:?}\nlevels = {:?}\n{rest}\n", vec![50.0; max]);
    [
        "[buffs]\nrage_attack = 20.0\n".into(),
        skill("slash", 40, 100.0, ""),
        skill("return_slash", 40, 120.0, ""),
        skill("kick", 40, 200.0, "cooldown = 10.0"),
        skill("stomp", 40, 300.0, ""),
        skill("spin", 40, 400.0, "cooldown = 8.0\ncharge = 2.0\nhits = 2"),
        "[skills.short_spin]\ntimes = 0.5\ncooldown = 8.0\ncharge = 1.0\nhits = 2\n".into(),
        format!("[skills.war_cry]\ncooldown = 30.0\nduration = {:?}\n", vec![10.0; 25]),
        format!("[procs.thorns]\nratio = 10.0\nlevels = {:?}\ninterval = 0.9\n", vec![5.0; 40]),
        "[procs.bleed]\ntick = 0.1\nduration = 5.0\n".into(),
    ]
    .concat()
}
const TIMING: &str = "reference_speed = 100.0\njitter = 0.0\n[gap.kick]\ndefault = 1.0\n[gap.slash]\ndefault = 1.0\nchain = 0.5\n[gap.return_slash]\ndefault = 1.0
[gap.spin]\ndefault = 1.0\n[gap.stomp]\ndefault = 1.0\n[gap.war_cry]\ndefault = 1.0\n[delay]\nblow = 0.2\nsecond_blow = 0.4\nshout = 0.1\n";
fn data() -> GameData {
    GameData::parse(Box::leak(Box::new(knight())), &super::fixture("data/game.toml"), &numbers(), TIMING).unwrap_or_else(|e| panic!("{e}"))
}
fn sheet(specs: &str) -> String {
    let stats = "critical_hit = 0\ncrit_damage_boost = 0\ndouble = 0\nperfect = 0\nmulti_hit = 0\ncooldown_reduction = 0\ncombat_speed = 0\nattack = 1000\ngear_attack = 0
attack_increase = 0\npve_attack = 0\nfront_attack = 0\nweapon_damage_boost = 0\npower_shard_damage_boost = 0\ndamage_boost = 0\npve_damage_boost = 0\nmax_mp = 1000\nmp_regen = 0\nmp_cost_reduction = 0";
    format!("name = \"Sir\"\nclass = \"knight\"\n[stats]\n{stats}\n[levels]\nkick = 20\nslash = 20\nspin = 20\nthick_skin = 1\n[stigmas]\nwar_cry = 5\n[specs]\n{specs}")
}
fn sir(specs: &str) -> Model {
    Model::new(&Character::parse(&sheet(specs)).unwrap(), &data()).unwrap_or_else(|e| panic!("{e}"))
}
fn knight() -> Class {
    Class::parse(KNIGHT).unwrap()
}
fn refused(from: &str, to: &str) -> String {
    assert!(KNIGHT.contains(from), "{from}");
    Class::parse(&KNIGHT.replacen(from, to, 1)).err().unwrap_or_else(|| panic!("accepted: {to}"))
}

#[test]
fn a_class_is_what_its_file_says() {
    let c = knight();
    let skill = |name: &str| c.skill(name).unwrap();
    let names = |v: Vec<_>| v.into_iter().map(|s| c.skills[s].label.clone()).collect::<Vec<_>>();
    assert_eq!(names(c.own_level().collect()), ["Kick", "Slash", "Spin"]);
    assert_eq!(names(c.stigmas().collect()), ["War Cry"]);
    let (short, stomp, back) = (&c.skills[skill("short_spin")], &c.skills[skill("stomp")], &c.skills[skill("return_slash")]);
    assert_eq!((short.button, short.leader), (skill("spin"), skill("spin")));
    assert_eq!((stomp.button, stomp.leader, stomp.needs), (skill("stomp"), skill("kick"), Some((skill("kick"), 3))));
    assert_eq!((back.button, back.leader), (skill("return_slash"), skill("slash")));
    let kinds: Vec<_> = c.sources.iter().map(|x| (x.element, x.kind, x.direct())).collect();
    assert_eq!(kinds[4..], [(Element::Physical, Kind::Own, true), (Element::Physical, Kind::Triggered, false), (Element::Physical, Kind::Burn, false)]);
    assert_eq!(c.buffs[c.buff("rage").unwrap()].from, Some(skill("war_cry")));
}
/// Damage per hit before luck, and hits, of a source.
pub(super) fn hit(m: &Model, o: &Outcome, source: &str) -> (f64, u32) {
    let s = m.class.sources.ids().find(|s| m.class.sources[*s].name == source).unwrap();
    ((o.neutral[s] / o.hits[s].max(1) as f64 * 1e6).round() / 1e6, o.hits[s])
}
fn fight(m: &Model, list: &str, length: f64) -> Outcome {
    let o = Options { length, luck: false, end_hp: 100.0, record: true, dummy: false, from_hit: false, close: false, front: 1.0, back: 0.0, late: 0.0 };
    Sim::new(m, o, 1).run(&parse(m.class, "t", list).unwrap())
}
/// A whole fight of a class the program has never heard of. The dummy takes 175 Attack off, which leaves 825.
#[test]
fn a_made_up_class_can_fight() {
    let m = sir("kick = [1, 3]\nspin = [1]");
    // One of each. Slash 825 + 50, its return 1.2 x 825 + 50, Kick 2 x 825 + 50, Stomp 3 x 825 + 50.
    let o = fight(&m, "opener:\nslashes\nslashes\nkick\nstomp\npriority:\nwait if time < 99", 12.0);
    assert_eq!([hit(&m, &o, "slash"), hit(&m, &o, "return_slash"), hit(&m, &o, "kick"), hit(&m, &o, "stomp")], [(875.0, 1), (1040.0, 1), (1700.0, 1), (2525.0, 1)]);
    // A tenth of Kick for each of 5 seconds, and thorns at most every 0.9 s: at 0.2, 1.7 and 2.7 s, not at 0.7.
    assert_eq!((hit(&m, &o, "bleed"), hit(&m, &o, "thorns")), ((170.0, 5), (87.5, 3)));
    let when: Vec<f64> = o.log.iter().map(|x| (x.0 * 100.0).round() / 100.0).collect();
    assert_eq!(when, [0.0, 0.5, 1.5, 2.5]);
    // Stomp takes a second off Kick, which is cast at 0, 9, 18 ... and opens it again each time.
    let o = fight(&m, "stomp\nkick", 30.0);
    let (kick, stomp) = (m.class.skill("kick").unwrap(), m.class.skill("stomp").unwrap());
    assert_eq!((o.casts[kick], o.casts[stomp]), (4, 4));
    // War Cry: 200 more Attack for 10 s, and 10% on earth, which is only Stomp: (3 x 1025 + 50) x 1.1.
    let o = fight(&m, "opener:\nwar_cry\nkick\nstomp\npriority:\nwait if time < 99", 9.0);
    assert_eq!((hit(&m, &o, "kick"), hit(&m, &o, "stomp")), ((2100.0, 1), (3437.5, 1)));
    // Half the charge with the specialisation: 1 s, and half of that for the short version, which does half the damage once.
    let o = fight(&m, "opener:\nspin\npriority:\nwait if time < 99", 5.0);
    assert_eq!((hit(&m, &o, "spin"), o.log[0].0), (((4.0 * 825.0 + 50.0 / 2.0) / 2.0, 2), 1.0));
    let o = fight(&m, "opener:\nshort_spin\npriority:\nwait if time < 99", 5.0);
    assert_eq!((hit(&m, &o, "spin"), o.log[0].0), (((4.0 * 825.0 + 50.0 / 2.0) / 4.0, 1), 0.5));
    // Without its specialisations: no Stomp, no bleeding.
    let m = sir("kick = [2]");
    let o = fight(&m, "stomp\nkick", 11.0);
    assert_eq!((o.casts[kick], o.casts[stomp], hit(&m, &o, "bleed").1), (3, 0, 0));
}
#[test]
fn a_class_and_its_numbers_must_fit() {
    let read = |class: &str, n: &str, t: &str| GameData::parse(Box::leak(Box::new(Class::parse(class).unwrap())), &super::fixture("data/game.toml"), n, t).err().unwrap_or_else(|| "accepted".into());
    let n = numbers();
    for (e, says) in [
        (read(KNIGHT, &n.replace("rage_attack", "rage_atack"), TIMING), "has no rage_attack"),
        (read(KNIGHT, &n.replace("[buffs]", "[buffs]\nmore = 1.0"), TIMING), "nothing uses more"),
        (read(KNIGHT, &n.replace("[procs.thorns]", "[procs.thorn]"), TIMING), "has no"),
        (read(KNIGHT, &n, &TIMING.replace("shout", "scream")), "[delay] has no shout"),
        (read(KNIGHT, &n, &TIMING.replace("shout", "scream = 0.1\nshout")), "nothing uses scream"),
    ] {
        assert!(e.contains(says), "{e}");
    }
}
#[test]
fn rotations_speak_the_language_of_their_class() {
    let c = knight();
    let r = parse(&c, "t", "requires:\nspin level 5\nopener:\nslashes\nwar_cry\npriority:\nspin if rage.up and chain == 2\nkick if stomp.cooldown < 3\nslashes").unwrap();
    assert_eq!(r.opener, [c.skill("slash").unwrap(), c.skill("war_cry").unwrap()]);
    assert_eq!(r.list[2].action, Action::Chain);
    let asked: Vec<_> = r.list[0].cond.as_ref().unwrap().vars().iter().filter_map(|v| v.skill(&c)).collect();
    assert_eq!(asked, [c.skill("war_cry").unwrap()]);
    // Another class's names are unknown, and no message mentions them.
    for (line, says) in [
        ("hellfire", "unknown skill hellfire; use one of wait, slashes, kick, spin, short_spin, stomp, war_cry"),
        ("flame_arrow_chain", "unknown skill flame_arrow_chain"),
        ("return_slash", "use slashes; it casts the next step by itself"),
        ("kick if overheated.up", "overheated is not a buff or debuff; use one of rage"),
        ("kick if spin.cooldown", "`spin.cooldown < 3`"),
        ("kick if 7", "`time < 7`"),
        ("kick if rage.up < 3", "write `rage.up` or `not rage.up`"),
    ] {
        let e = parse(&c, "t", line).err().unwrap_or_else(|| panic!("accepted: {line}"));
        assert!(e.contains(says), "{line}: {e}");
        assert!(line.contains("flame") || !e.contains("flame"), "{e}");
    }
    let e = parse(&c, "t", "requires:\nshort_spin\npriority:\nkick").err().unwrap();
    assert!(e.contains("short_spin comes with spin"), "{e}");
}
#[test]
fn a_class_without_a_main_chain() {
    let c = Class::parse(&KNIGHT.replace("main = true", "")).unwrap();
    assert!(c.main_chain().is_none());
    assert_eq!(parse(&c, "t", "slash").unwrap().list[0].action, Action::Cast(c.skill("slash").unwrap()));
    assert!(parse(&c, "t", "return_slash").err().unwrap().contains("use slashes; it casts Return Slash by itself"));
    assert!(parse(&c, "t", "slashes").err().unwrap().contains("use one of wait, kick, slash, spin"));
}
#[test]
fn mistakes_in_a_class_file() {
    for (from, to, says) in [
        ("name = \"kick\"", "name = \"spin\"", "skills: number 4 is spin again"),
        ("[\"thick_skin\"]", "[\"kick\"]", "kick again"),
        ("button = \"spin\"", "button = \"spinn\"", "unknown skill spinn"),
        ("level_of = \"kick\"", "level_of = \"short_spin\"", "stomp takes its button or level from a skill"),
        ("spec = 3 }", "spec = 6 }", "from 1 to 5"),
        ("{ spec = 2, cooldown_add = -5 },", "", "skill kick: nothing says what specialisation 2 does"),
        ("cooldown_add = -5", "cooldown_ad = -5", "cooldown_ad"),
        ("{ spec = 2, cooldown_add = -5 }", "{ spec = 2 }", "either changes something or says why not"),
        ("steps = [{ give = \"rage\", after = \"shout\" }]", "", "skill war_cry: needs `steps`"),
        ("land = \"kick\", after", "land = \"kik\", after", "unknown source kik"),
        ("{ land = \"slash\", after = \"blow\" }", "{ land = \"slash\" }", "needs `after`"),
        ("{ sooner = \"kick\", by = 1 }", "{ sooner = \"kick\", by = 1, land = \"kick\" }", "exactly one thing"),
        ("{ sooner = \"kick\", by = 1 }", "{ sooner = \"kick\" }", "needs `by`"),
        ("  { open = \"stomp\", lasts = 2 },\n", "", "skill stomp: `opened` goes with a step"),
        ("passive = \"thick_skin\"", "", "needs one of `skill`"),
        ("attack = \"rage_attack\"", "", "[[mods]] number 1: changes nothing"),
        ("steps = [\"slash\", \"return_slash\"]", "steps = [\"slash\"]", "needs two steps"),
        ("element = \"physical\"", "element = \"holy\"", "holy"),
        ("element = \"physical\"\n", "", "element"),
        ("label = \"Bleeding\"", "label = \"Thorns\"", "Thorns again"),
        ("show = true", "shown = true", "shown"),
    ] {
        let e = refused(from, to);
        assert!(e.contains("class.toml") && e.contains(says), "{to}: {e}");
    }
}
/// The constants the tests use for the Sorcerer are checked against the file when it is read.
#[test]
fn the_sorcerer_matches_its_constants() {
    let c = crate::tests::sorcerer::class();
    assert_eq!(c.skills[crate::tests::sorcerer::skill::Hellfire].label, "Hellfire");
    assert_eq!((c.skills.len(), c.sources.len(), c.buffs.len()), (25, 29, 12));
}
/// A folder with a class the program does not know, next to one it does.
#[test]
fn a_folder_can_hold_a_class_of_its_own() {
    use crate::{compare::*, config, library::Library, rotation};
    let folder = super::root("target/test_knight");
    let write = |name: &str, text: &str| {
        let p = folder.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    };
    write("knight/class.toml", KNIGHT);
    write("knight/skills.toml", &numbers());
    write("knight/timing.toml", TIMING);
    let library = Library::with(&folder).unwrap();
    assert_eq!(library.names(), ["sorcerer", "cleric", "chanter", "knight"]);
    let sir = config::load(&write("sir.toml", &sheet("kick = [1, 3]")), &library, None).unwrap();
    // What the folder does not have comes from the program, and the player is told.
    assert!(sir.notes[0].contains("has no game.toml for the Knight"), "{:?}", sir.notes);
    let reference = config::load(&super::root("tests/fixtures/reference_multihit_hellfire.toml"), &library, None).unwrap();
    assert!(reference.notes[0].contains("has no game.toml and no skills.toml and no timing.toml for the Sorcerer"), "{:?}", reference.notes);
    let kicks = rotation::load(&library, &write("kicks.txt", "class: knight\nstomp\nkick\nslashes")).unwrap();
    let guide = rotation::load(&library, &super::root("tests/fixtures/double_hellfire_guide.txt")).unwrap();
    assert_eq!((kicks.class.as_str(), guide.class.as_str()), ("knight", "sorcerer"));
    // Each plays the rotations of its class, in one table.
    let set = Settings { fights: 2, time: 20.0, ..Default::default() };
    let rows = compare(&set, &[reference, sir], &[kicks.clone(), guide.clone()]).unwrap();
    let names: Vec<_> = rows.iter().map(|r| (r.class.name.as_str(), r.name.as_str())).collect();
    assert_eq!(names, [("sorcerer", "Reference, Multi-Hit Hellfire | Double Hellfire guide"), ("knight", "Sir | kicks")]);
    let sir = || config::load(&folder.join("sir.toml"), &library, None).unwrap();
    for (models, rotations, says) in [
        (vec![sir()], vec![guide.clone()], "none of these rotations is for Sir, a Knight"),
        (vec![sir()], vec![kicks.clone(), guide.clone()], "is for the class sorcerer, and none of these characters is one"),
    ] {
        let e = compare(&set, &models, &rotations).err().unwrap();
        assert!(e.contains(says), "{e}");
    }
    assert!(one_fight(&set, &sir(), &guide).err().unwrap().contains("Sir is a Knight, but"));
    // Files that do not say their class, or one there is not.
    let e = rotation::load(&library, &write("lost.txt", "kick")).err().unwrap();
    assert!(e.contains("unknown skill kick") && e.contains("add a line such as `class: sorcerer`"), "{e}");
    let e = rotation::load(&library, &write("lost.txt", "class: wizard\nkick")).err().unwrap();
    assert!(e.contains("unknown class wizard; use one of sorcerer, cleric, chanter, knight"), "{e}");
    let e = config::load(&write("lost.toml", &sheet("").replace("class = \"knight\"", "class = \"night\"")), &library, None).err().unwrap();
    assert!(e.contains("lost.toml") && e.contains("unknown class night"), "{e}");
    assert!(parse(super::sorcerer::class(), "t", "class: knight\nblaze").err().unwrap().contains("this is for the class knight, not sorcerer"));
    // Folders that would silently change nothing.
    std::fs::create_dir_all(folder.join("empty")).unwrap();
    assert!(Library::with(&folder.join("empty")).err().unwrap().contains("no numbers in there"));
    write("old/sorcerer.toml", "");
    assert!(Library::with(&folder.join("old")).err().unwrap().contains("an old folder"));
}
