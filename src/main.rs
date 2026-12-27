//! The command line: reads options, prints results. tools/*.py read what it prints.
use aion2_sim::class::Class;
use aion2_sim::compare::{self, Settings, Summary};
use aion2_sim::config;
use aion2_sim::library::{Library, DEFAULT};
use aion2_sim::rotation;
use std::path::PathBuf;

const HELP: &str = "\
Redox Aion 2 Sim: compare rotations

  aion2-sim run -r <rotation> [-r <rotation> ...] [options]
  aion2-sim timeline -r <rotation> [options]     print every cast of one fight of the full length
  aion2-sim replay <casts file> [options]        play a fixed list of cast times
  aion2-sim list [--class <name>]                the classes, or all names of one class, as JSON for other programs
  aion2-sim --version

Options
  -r, --rotation <file>    a rotation file, such as those in rotations/. Repeat to compare rotations
  -c, --character <file>   your character file. Repeat to compare builds. Without it a made-up character of that class plays
  -n, --fights <count>     default 1000, at most 1000000
  -t, --time <seconds>     fight length, default 60
      --vary <percent>     spread fight lengths evenly by this much either way, default 0
      --luck               roll crit, Double, Perfect and Multi-Hit instead of averaging them
      --end-hp <percent>   target HP at the end, default 100
      --dummy              model the training dummy: its small HP cuts burns short
      --from-hit           start the clock at the first damage, up to 3 s after the first cast
      --late <seconds>     press what the rotation marks `by hand` this much too late on average, such as 0.3. Default 0: perfect hands
      --close              stand next to the target, where nothing has to fly. Default is at range
      --seed <number>      default 1
      --details            damage breakdown of every combination
      --target <name>      fight an enemy from data/targets.toml, such as ludra, instead of the character file's [target]
      --position <where>   front (default), back, side, or percent of front and back such as 58/27; the rest is from the side
      --party <who>        a support: add what the rest of the party does with your buffs. default is templar,dps,dps,dps;
                           else class names with commas between them. They have the gear of your first build, whatever you change on the others
      --party-dps <number> what those do together without your buffs, to compare several runs
      --data <folder>      use the numbers in there, laid out as data/, before those built into the program. May hold classes of your own

Character and rotation files say their class: class = \"sorcerer\", class: sorcerer. Without it they are a Sorcerer's.
AGENTS.md is for AI assistants that run this for a player. README.md and docs/ explain the files and the results.
";

struct Args {
    rotations: Vec<PathBuf>,
    characters: Vec<PathBuf>,
    data: Option<PathBuf>,
    details: bool,
    file: Option<PathBuf>,
    set: Settings,
    class: Option<String>,
    target: Option<String>,
    party: Option<String>,
    party_dps: Option<f64>,
}

fn parse_args(cmd: &str, a: &[String]) -> Result<Args, String> {
    let mut r = Args { rotations: vec![], characters: vec![], data: None, details: false, file: None, set: Settings::default(), class: None, target: None, party: None, party_dps: None };
    let mut i = a.iter();
    while let Some(x) = i.next() {
        let mut val = || i.next().ok_or(format!("{x} needs a value"));
        fn num<T: std::str::FromStr>(k: &str, v: &str) -> Result<T, String> {
            v.parse().map_err(|_| format!("{k}: {v} is not a valid number"))
        }
        match x.as_str() {
            "-r" | "--rotation" => r.rotations.push(val()?.into()),
            "-c" | "--character" => r.characters.push(val()?.into()),
            "-n" | "--fights" => r.set.fights = num(x, val()?)?,
            "-t" | "--time" => r.set.time = num(x, val()?)?,
            "--vary" => r.set.vary = num(x, val()?)?,
            "--end-hp" => r.set.end_hp = num(x, val()?)?,
            "--seed" => r.set.seed = num(x, val()?)?,
            "--data" => r.data = Some(val()?.into()),
            "--class" if cmd == "list" => r.class = Some(val()?.into()),
            "--target" => r.target = Some(val()?.into()),
            "--position" => (r.set.front, r.set.back) = position(val()?)?,
            "--late" if cmd == "run" || cmd == "timeline" => r.set.late = num(x, val()?)?,
            "--party" if cmd == "run" => r.party = Some(val()?.into()),
            "--party-dps" if cmd == "run" => r.party_dps = Some(num(x, val()?)?),
            "--dummy" => r.set.dummy = true,
            "--from-hit" => r.set.from_hit = true,
            "--close" => r.set.close = true,
            "--luck" => r.set.luck = true,
            "--details" => r.details = true,
            _ if x.starts_with('-') => return Err(format!("unknown option {x}")),
            _ if cmd != "replay" => return Err(format!("unexpected {x}; put -r before each rotation")),
            _ if r.file.is_none() => r.file = Some(x.into()),
            _ => return Err(format!("unexpected {x}; replay plays one casts file")),
        }
    }
    if cmd == "replay" && !r.rotations.is_empty() {
        return Err("replay plays a casts file and takes no rotation".into());
    }
    if cmd != "run" && r.rotations.len().max(r.characters.len()) > 1 {
        let what = if cmd == "replay" { "casts file" } else { "rotation" };
        return Err(format!("{cmd} takes one {what} and one character; `run` compares several"));
    }
    match r.party_dps {
        Some(_) if r.party.is_none() => return Err("--party-dps goes with --party".into()),
        Some(x) if !(0.0..=1e9).contains(&x) => return Err(format!("--party-dps {x}: must be between 0 and 1000000000")),
        _ => {}
    }
    r.set.check()?;
    Ok(r)
}

/// Percent of the time in front of the target and behind it.
fn position(s: &str) -> Result<(f64, f64), String> {
    let number = |x: &str| x.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    Ok(match s {
        "front" => (100.0, 0.0),
        "back" => (0.0, 100.0),
        "side" => (0.0, 0.0),
        _ => s.split_once('/').and_then(|(a, b)| Some((number(a)?, number(b)?))).ok_or(format!("--position {s}: use front, back, side, or percent of front and back such as 58/27"))?,
    })
}
fn target(a: &Args, library: &Library) -> Result<Option<config::Target>, String> {
    a.target.as_ref().map(|x| library.target(x)).transpose()
}
/// The characters given, or else the example of this class.
fn characters(a: &Args, library: &Library, class: &str) -> Result<Vec<config::Model>, String> {
    let against = target(a, library)?;
    if a.characters.is_empty() {
        return Ok(vec![config::example(class, library, against.as_ref())?]);
    }
    a.characters.iter().map(|p| config::load(p, library, against.as_ref())).collect()
}
/// Said with every result of a character nobody gave.
fn made_up(a: &Args, m: &config::Model) -> Option<String> {
    a.characters.is_empty().then(|| format!("no character was given with -c, so this is {}, a made-up one. These are not your numbers", m.name))
}
fn library(a: &Args) -> Result<Library, String> {
    a.data.as_ref().map_or_else(|| Ok(Library::built_in()), |p| Library::with(p))
}
fn details(c: &Class, s: &Summary) {
    println!("  {:<24}{:>9}{:>9}{:>9}", "Damage", "Total", "Share", "Hits");
    let mut o: Vec<_> = c.sources.ids().filter(|x| s.by[*x] > 0.0).collect();
    o.sort_by(|a, b| s.by[*b].total_cmp(&s.by[*a]));
    for x in o {
        println!("  {:<24}{:>8.2}M{:>8.1}%{:>9.1}", c.sources[x].label, s.by[x] / 1e6, 100.0 * s.by[x] / s.damage, s.hits[x]);
    }
    let casts: Vec<_> = c.skills.ids().filter(|x| s.casts[*x] > 0.0).map(|x| format!("{} {:.1}", c.skills[x].label, s.casts[x])).collect();
    println!("  Casts: {}", casts.join(", "));
    let up: Vec<_> = c.buffs.ids().filter(|b| c.buffs[*b].show).map(|b| format!("{} {:.0}%", c.buffs[b].label, 100.0 * s.uptime[b])).collect();
    println!("  Uptime: {}", up.join(", "));
    println!("  Lowest MP {:.0}. Nothing to cast for {:.1} s\n", s.min_mp, s.idle);
}

fn run(a: &Args) -> Result<(), String> {
    if a.rotations.is_empty() {
        return Err("give at least one rotation with -r".into());
    }
    let library = library(a)?;
    let rots = a.rotations.iter().map(|p| rotation::load(&library, p)).collect::<Result<Vec<_>, _>>()?;
    let models = characters(a, &library, &rots[0].class)?;
    let mut set = a.set.clone();
    if let Some(x) = &a.party {
        let mut party = library.party(x)?;
        party.dps = a.party_dps;
        set.party = Some(party);
    }
    let rows = compare::compare(&set, &models, &rots)?;
    if let Some(x) = made_up(a, &models[0]) {
        println!("Note: {x}");
    }
    let mut said: Vec<(String, Vec<&str>)> = vec![];
    let mut say = |who, text: String| match said.iter_mut().find(|x| x.0 == text) {
        Some(x) => x.1.push(who),
        None => said.push((text, vec![who])),
    };
    for m in &models {
        if compare::alone(&set, m) {
            say(&m.name, "only your own damage counts here; --party default adds what your buffs do for the others".into());
        }
        m.notes.iter().cloned().chain(compare::idle_stats(m)).for_each(|n| say(&m.name, n));
    }
    rows.iter().for_each(|r| r.notes.iter().for_each(|n| say(&r.name, n.clone())));
    for (text, who) in said {
        // The same for everybody is said once.
        let who = if who.len() > 2 { format!("{} and {} more", who[0], who.len() - 1) } else { who.join(" and ") };
        println!("Note, {who}: {text}");
    }
    let spread = if a.set.vary > 0.0 { format!(" ±{}%", a.set.vary) } else { String::new() };
    println!("{} fights each, {} s{spread}, {}", a.set.fights, a.set.time, if a.set.luck { "luck rolled" } else { "luck averaged out" });
    println!("{}{}\n", setting(a, &models), late(&a.set, rots.iter().any(rotation::Rotation::by_hand)));
    let w = rows.iter().map(|r| r.name.chars().count()).max().unwrap().max(8) + 2;
    if let Some(p) = &set.party {
        println!("{:<w$}{:>10}{:>10}{:>10}{:>10}{:>12}{:>10}", "Rotation", "You", "Others", "Lift", "Together", "vs first", "margin");
        for r in &rows {
            let others = r.party.unwrap_or(0.0);
            let show = |x: Option<f64>, f: fn(f64) -> String| x.map_or("-".into(), f);
            let (gain, margin) = (show(r.gain, |x| format!("{x:+.2}%")), show(r.margin, |x| format!("±{x:.2}%")));
            let lift = 100.0 * (r.summary.lift.iter().sum::<f64>() / r.summary.lift.len() as f64 - 1.0);
            println!("{:<w$}{:>9.1}k{:>9.1}k{:>9.1}%{:>9.1}k{gain:>12}{margin:>10}", r.name, (r.dps - others) / 1e3, others / 1e3, lift, r.dps / 1e3);
        }
        let r = &rows[0];
        let base = r.party.unwrap_or(0.0) / (r.summary.lift.iter().sum::<f64>() / r.summary.lift.len() as f64);
        println!("\nDPS. Others: {}. Lift: how much more they do with your buffs. Without you they do {base:.0} together;", p.members.join(", "));
        println!("--party-dps {base:.0} keeps them the same in other runs.");
        println!("{MARGIN}\n");
        return tail(a, &rows);
    }
    println!("{:<w$}{:>10}{:>10}{:>12}{:>10}{:>8}", "Rotation", "Damage", "DPS", "vs first", "margin", "spread");
    for r in &rows {
        let show = |x: Option<f64>, f: fn(f64) -> String| x.map_or("-".into(), f);
        let (gain, margin) = (show(r.gain, |x| format!("{x:+.2}%")), show(r.margin, |x| format!("±{x:.2}%")));
        let spread = show(r.spread, |x| format!("{x:.1}%"));
        println!("{:<w$}{:>9.2}M{:>9.0}k{gain:>12}{margin:>10}{spread:>8}", r.name, r.summary.damage / 1e6, r.dps / 1e3);
    }
    println!("\n{MARGIN} spread: how much single fights vary.");
    println!();
    tail(a, &rows)
}
const MARGIN: &str = "\
vs first: against the first character with the first rotation you named, the row with \"-\".
margin: only the chance in these fights, not errors of the simulator itself. Take less than 1% as a tie.";
/// Said if hands are not perfect.
fn late(set: &Settings, by_hand: bool) -> String {
    if set.late > 0.0 && by_hand { format!(", what is pressed by hand comes {} s late", set.late) } else { String::new() }
}
/// Who fights what, from where.
fn setting(a: &Args, models: &[config::Model]) -> String {
    let mut who: Vec<String> = models.iter().map(|m| format!("{} ({})", m.name, m.class.label)).collect();
    if who.len() > 4 {
        who = vec![format!("{} characters", who.len())];
    }
    let mut targets: Vec<&str> = models.iter().map(|m| m.target.as_str()).collect();
    targets.dedup();
    let hp = if a.set.dummy { "with its own HP" } else if a.set.end_hp < 100.0 { "that loses HP over the fight" } else { "that never dies" };
    let from = match (a.set.front, a.set.back) {
        (100.0, _) => "from the front".into(),
        (_, 100.0) => "from behind".into(),
        (0.0, 0.0) => "from the side".into(),
        (f, b) => format!("{f}% from the front, {b}% from behind"),
    };
    format!("{} against {} {hp}, {from}, {}", who.join(", "), targets.join(" and "), if a.set.close { "next to it" } else { "at range" })
}
/// Warnings, and what one build did in detail.
fn tail(a: &Args, rows: &[compare::Row]) -> Result<(), String> {
    for r in rows {
        for x in &r.summary.warnings {
            println!("Warning, {}: {x}", r.name);
        }
        if a.details || rows.len() == 1 {
            println!("{}", r.name);
            details(r.class, &r.summary);
        }
    }
    Ok(())
}

fn timeline(a: &Args) -> Result<(), String> {
    let library = library(a)?;
    let r = rotation::load(&library, a.rotations.first().ok_or("give a rotation with -r")?)?;
    let m = characters(a, &library, &r.class)?.remove(0);
    let (length, s) = compare::one_fight(&a.set, &m, &r)?;
    // Not among the casts, which the tools read.
    for n in made_up(a, &m).iter().chain(&m.notes).chain(&compare::notes(&m, &r)).chain(&compare::no_hands(&a.set, &r)) {
        eprintln!("Note: {n}");
    }
    for w in &s.warnings {
        eprintln!("Warning: {w}");
    }
    println!("{}, {length:.0} s, {:.2}M damage{}\n", r.name, s.damage / 1e6, late(&a.set, r.by_hand()));
    for (t, k, used) in &s.log {
        let used = used.map_or(String::new(), |b| format!(" ({})", m.class.buffs[b].label));
        println!("{t:>7.2}  {}{used}", m.class.skills[*k].label);
    }
    Ok(())
}

fn replay(a: &Args) -> Result<(), String> {
    let casts = a.file.as_ref().ok_or("give a casts file")?;
    let library = library(a)?;
    let m = characters(a, &library, DEFAULT)?.remove(0);
    if let Some(x) = made_up(a, &m) {
        eprintln!("Note: {x}");
    }
    let casts = rotation::load_casts(m.class, casts)?;
    compare::check_target(&a.set, &m)?;
    let s = compare::replay(&a.set, &m, &casts);
    println!("total\t{:.0}", s.damage);
    for k in m.class.sources.ids() {
        if s.hits[k] > 0.0 {
            println!("{}\t{:.0}\t{:.0}\t{:.2}", m.class.sources[k].label, s.by[k], s.neutral[k], s.hits[k]);
        }
    }
    for w in s.warnings {
        println!("warning\t{w}");
    }
    Ok(())
}

/// JSON by hand: names are plain text, and nothing else is in there.
fn list(a: &Args) -> Result<(), String> {
    let text = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let array = |v: Vec<String>| format!("[{}]", v.join(", "));
    let library = library(a)?;
    let Some(name) = &a.class else {
        let all = library.names().iter().map(|x| Ok(format!("{{\"name\": {}, \"label\": {}}}", text(x), text(&library.class(x)?.label)))).collect::<Result<_, String>>()?;
        println!("{}", array(all));
        return Ok(());
    };
    let c = library.class(name)?;
    let skill = |s| text(&c.skills[s].name);
    let skills = c.skills.ids().map(|s| {
        let x = &c.skills[s];
        format!("  {{\"name\": {}, \"label\": {}, \"stigma\": {}, \"button\": {}, \"level_of\": {}}}", text(&x.name), text(&x.label), x.stigma, skill(x.button), skill(x.leader))
    });
    let chains = c.chains.iter().map(|x| format!("  {{\"name\": {}, \"main\": {}, \"steps\": {}}}", text(&x.name), x.main, array(x.steps.iter().map(|s| skill(*s)).collect())));
    let buffs = c.buffs.iter().map(|x| format!("  {{\"name\": {}, \"label\": {}}}", text(&x.name), text(&x.label)));
    let sources = c.sources.iter().map(|x| format!("  {{\"name\": {}, \"label\": {}}}", text(&x.name), text(&x.label)));
    let lines = |v: Vec<String>| format!("[\n{}\n ]", v.join(",\n"));
    println!("{{\"name\": {}, \"label\": {},", text(&c.name), text(&c.label));
    println!(" \"skills\": {},", lines(skills.collect()));
    println!(" \"chains\": {},", lines(chains.collect()));
    println!(" \"passives\": {},", array(c.passives.iter().map(|x| text(x)).collect()));
    println!(" \"buffs\": {},", lines(buffs.collect()));
    println!(" \"sources\": {}}}", lines(sources.collect()));
    Ok(())
}

fn main() {
    // Whoever reads this may stop early, as `| head` does. That is no crash.
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |x| {
        if x.payload().downcast_ref::<String>().is_some_and(|x| x.starts_with("failed printing to stdout")) {
            std::process::exit(0);
        }
        usual(x);
    }));
    let v: Vec<String> = std::env::args().skip(1).collect();
    let cmd = v.first().map(String::as_str).unwrap_or("help");
    let cmd = if v.iter().any(|x| x == "-h" || x == "--help") { "help" } else { cmd };
    let f = match cmd {
        "run" => run,
        "timeline" => timeline,
        "replay" => replay,
        "list" => list,
        "--version" | "-V" | "version" => {
            println!("Redox Aion 2 Sim {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "help" => {
            print!("{HELP}");
            return;
        }
        _ => {
            eprintln!("unknown command {cmd}\n\n{HELP}");
            std::process::exit(2);
        }
    };
    if let Err(e) = parse_args(cmd, &v[1..]).and_then(|a| f(&a)) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
