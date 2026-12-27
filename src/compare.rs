//! Many fights per rotation, and what they come to on average.
use crate::class::{Buff, Class, Skill, Src, Table};
use crate::config::Model;
use crate::engine::{Options, Outcome, Rng, Sim};
use crate::party::Party;
use crate::rotation::{Action, Rotation};

/// How to fight. Fight number i has the same length and seed for every rotation, so comparisons are paired.
#[derive(Clone)]
pub struct Settings {
    pub fights: usize,
    /// Seconds.
    pub time: f64,
    /// Fight lengths spread evenly by this many percent either way.
    pub vary: f64,
    pub luck: bool,
    pub end_hp: f64,
    pub dummy: bool,
    pub from_hit: bool,
    /// Stand next to the target, not at range.
    pub close: bool,
    /// Percent of the time in which you hit from the front and from behind. The rest is from the side.
    pub front: f64,
    pub back: f64,
    /// Seconds that lines marked `by hand` come late on average.
    pub late: f64,
    pub seed: u64,
    /// Count what your buffs do for these as well.
    pub party: Option<Party>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { fights: 1000, time: 60.0, vary: 0.0, luck: false, end_hp: 100.0, dummy: false, from_hit: false, close: false, front: 100.0, back: 0.0, late: 0.0, seed: 1, party: None }
    }
}
impl Settings {
    pub fn check(&self) -> Result<(), String> {
        for (name, x, ok, want) in [
            ("fights", self.fights as f64, (1..=1_000_000).contains(&self.fights), "from 1 to 1,000,000"),
            ("time", self.time, self.time > 0.0 && self.time <= 3600.0, "more than 0 and at most 3600 seconds"),
            ("vary", self.vary, (0.0..=99.0).contains(&self.vary), "from 0 to 99 percent"),
            ("position: front", self.front, (0.0..=100.0).contains(&self.front), "from 0 to 100 percent"),
            ("position: back", self.back, (0.0..=100.0 - self.front).contains(&self.back), "from 0 to 100 percent, front and back together"),
            ("late", self.late, (0.0..=5.0).contains(&self.late), "from 0 to 5 seconds; a person needs about 0.2 to 0.5"),
            ("end-hp", self.end_hp, (0.0..=100.0).contains(&self.end_hp), "from 0 to 100 percent"),
        ] {
            if !ok {
                return Err(format!("{name} {x}: must be {want}"));
            }
        }
        if self.dummy && self.end_hp < 100.0 {
            return Err("--dummy has its own HP, so --end-hp does not work with it".into());
        }
        Ok(())
    }
    /// Mixed first, so that seeds 1 and 2 do not share all but one of their fights.
    pub(crate) fn seed(&self, i: usize) -> u64 {
        Rng::new(self.seed).bits().wrapping_add(i as u64)
    }
    pub(crate) fn length(&self, i: usize) -> f64 {
        let u = Rng::new(self.seed(i) ^ 0x55AA).f() * 2.0 - 1.0;
        self.time * (1.0 + self.vary / 100.0 * u)
    }
    pub(crate) fn options(&self, length: f64) -> Options {
        Options { length, luck: self.luck, end_hp: self.end_hp, record: false, dummy: self.dummy, from_hit: self.from_hit, close: self.close, front: self.front / 100.0, back: self.back / 100.0, late: self.late }
    }
}

/// Averages over many fights.
pub struct Summary {
    /// Of every fight.
    pub dps: Vec<f64>,
    /// Of every fight: how many times its usual damage the rest of your party did.
    pub lift: Vec<f64>,
    pub damage: f64,
    pub by: Table<Src, f64>,
    /// Before crit, Double, Perfect and Multi-Hit.
    pub neutral: Table<Src, f64>,
    pub hits: Table<Src, f64>,
    pub casts: Table<Skill, f64>,
    pub uptime: Table<Buff, f64>,
    pub min_mp: f64,
    pub idle: f64,
    pub warnings: Vec<String>,
}
/// Plays every fight, on all cores. `play` gives the length and the result of fight number i.
pub(crate) fn average(fights: usize, play: impl Fn(usize) -> (f64, Outcome) + Sync) -> Summary {
    let threads = std::thread::available_parallelism().map_or(4, |x| x.get()).min(fights);
    let play = &play;
    let mut all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..threads).map(|k| s.spawn(move || (k..fights).step_by(threads).map(|i| (i, play(i))).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|x| x.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    let n = all.len() as f64;
    // All are of one class, so any of them says how long the tables are.
    let (_, (_, one)) = &all[0];
    let mut s = Summary {
        dps: vec![],
        lift: vec![],
        damage: all.iter().map(|(_, (_, o))| o.damage).sum::<f64>() / n,
        by: one.by.map(|_| 0.0),
        neutral: one.neutral.map(|_| 0.0),
        hits: one.hits.map(|_| 0.0),
        casts: one.casts.map(|_| 0.0),
        uptime: one.uptime.map(|_| 0.0),
        min_mp: f64::INFINITY,
        idle: 0.0,
        warnings: vec![],
    };
    for (_, (length, o)) in all {
        s.dps.push(o.damage / length);
        s.lift.push(o.lift);
        for i in o.by.ids() {
            s.by[i] += o.by[i] / n;
            s.neutral[i] += o.neutral[i] / n;
            s.hits[i] += o.hits[i] as f64 / n;
        }
        for i in o.casts.ids() {
            s.casts[i] += o.casts[i] as f64 / n;
        }
        for i in o.uptime.ids() {
            s.uptime[i] += o.uptime[i] / length / n;
        }
        s.min_mp = s.min_mp.min(o.min_mp);
        s.idle += o.idle / n;
        for w in o.warnings {
            if !s.warnings.contains(&w) {
                s.warnings.push(w);
            }
        }
    }
    s
}
pub(crate) fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}
/// Standard deviation. NaN for a single value, which says nothing about it.
pub(crate) fn sd(v: &[f64]) -> f64 {
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

/// The dummy's HP makes no sense for a character that fights a boss.
pub fn check_target(set: &Settings, m: &Model) -> Result<(), String> {
    if set.dummy && m.boss {
        return Err(format!("--dummy is the training dummy's HP, but {} has [target] boss = true", m.name));
    }
    Ok(())
}
/// Everything the rotation needs that this build lacks: what it casts, unless optional, and what it lists under `requires:`.
pub fn unmet(m: &Model, r: &Rotation) -> Vec<String> {
    let mut lacks = vec![];
    let skills = &m.class.skills;
    let casts = r.skills();
    let needed = |s: &Skill| !r.optional.contains(s) && (casts.contains(s) || r.requires.iter().any(|n| n.skill == *s));
    for s in skills.ids().filter(|s| needed(s) && !m.equipped[*s]) {
        let label = &skills[s].label;
        lacks.push(match skills[s].needs {
            Some((other, spec)) => format!("{} specialisation {spec}, for {label}", skills[other].label),
            _ if skills[s].stigma => format!("the stigma {label}"),
            _ => format!("the skill {label}"),
        });
    }
    for n in r.requires.iter().filter(|n| m.equipped[n.skill]) {
        let (s, level) = (n.skill, m.levels[n.skill]);
        if level < n.level {
            lacks.push(format!("{} level {} (it is {level})", skills[s].label, n.level));
        }
        for x in n.specs.iter().filter(|x| !m.spec(s, **x)) {
            lacks.push(format!("{} specialisation {x}", skills[s].label));
        }
    }
    lacks
}
/// Whether both are of one class.
fn fits(m: &Model, r: &Rotation) -> bool {
    m.class.name == r.class
}
/// Refuses a build that cannot play the rotation as it is meant.
pub fn check(m: &Model, r: &Rotation) -> Result<(), String> {
    if !fits(m, r) {
        return Err(format!("{} is a {}, but {} is for the class {}", m.name, m.class.label, r.name, r.class));
    }
    match unmet(m, r) {
        x if x.is_empty() => Ok(()),
        x => Err(format!("{} cannot use {}. Missing: {}", m.name, r.name, x.join("; "))),
    }
}

/// Whether the build has buffs for others that nobody is there to get.
pub fn alone(set: &Settings, m: &Model) -> bool {
    set.party.is_none() && !m.rules.party.is_empty()
}
/// Stats that do nothing against this target. Players take them for worthless, or for a mistake.
pub fn idle_stats(m: &Model) -> Vec<String> {
    let mut v = vec![];
    let enough = m.crit_resist + 10.0 * m.g.crit_cap;
    if m.critical_hit > enough {
        v.push(format!("Critical Hit above {enough:.0} does nothing against this target, because crit chance ends at {:.0}%; targets with crit resist need more", m.g.crit_cap));
    }
    if !m.boss && m.stats.boss_attack + m.stats.boss_damage_boost > 0.0 {
        v.push("Boss Attack and Boss Damage Boost do nothing against this target, because it is not a boss; see --target".into());
    }
    v
}
/// Conditions that ask about a stigma this build lacks: they are always the same, which may not be meant.
pub fn notes(m: &Model, r: &Rotation) -> Vec<String> {
    let asked = r.list.iter().filter_map(|l| l.cond.as_ref()).flat_map(|c| c.vars()).filter_map(|v| v.skill(m.class)).collect::<Vec<_>>();
    let missing = |s: &Skill| asked.contains(s) && !m.equipped[*s] && !r.optional.contains(s);
    let skills = &m.class.skills;
    skills.ids().filter(missing).map(|s| format!("a condition names {}, {} this build does not have", skills[s].name, if skills[s].stigma { "a stigma" } else { "a skill" })).collect()
}

/// Late presses that change nothing, because the rotation does not say what is pressed by hand.
pub fn no_hands(set: &Settings, r: &Rotation) -> Option<String> {
    (set.late > 0.0 && !r.by_hand()).then(|| "--late changes nothing here, because no line of this rotation is marked `by hand`; right only if you hold every button or have it in the game's Macro".into())
}
/// Lines that never did anything in any fight. Usually one above them always goes first.
fn never_cast(set: &Settings, m: &Model, r: &Rotation, s: &Summary) -> Option<String> {
    let mut all: Vec<Skill> = r.list.iter().filter_map(|l| match l.action {
        Action::Cast(k) => Some(k),
        _ => None,
    }).collect();
    all.dedup();
    let mut idle: Vec<&str> = vec![];
    for k in all.into_iter().filter(|k| s.casts[*k] == 0.0 && m.equipped[*k]) {
        let name = m.class.skills[k].label.as_str();
        if !idle.contains(&name) {
            idle.push(name);
        }
    }
    let why = if set.late > 0.0 && r.by_hand() { "Either a line above always goes first, or the condition is never true, or not for long enough to press it by hand" } else { "Either a line above always goes first, or the condition is never true" };
    (!idle.is_empty()).then(|| format!("never cast: {}. {why}", idle.join(", ")))
}

/// One build with one rotation. Percentages that cannot be worked out are None.
pub struct Row {
    pub name: String,
    pub class: &'static Class,
    pub notes: Vec<String>,
    pub summary: Summary,
    pub dps: f64,
    /// What the rest of the party did, if there is one. `dps` and what follows from it are with that.
    pub party: Option<f64>,
    /// How much single fights vary, in %.
    pub spread: Option<f64>,
    /// Gain over the first row in %, and the 95% sampling error of that. None for the first row itself.
    pub gain: Option<f64>,
    pub margin: Option<f64>,
}
impl Row {
    pub(crate) fn new(class: &'static Class, name: String, summary: Summary, first: Option<&Row>) -> Row {
        let dps = mean(&summary.dps);
        let percent = |x: f64, of: f64| Some(100.0 * x / of).filter(|x| x.is_finite());
        let mut row = Row { name, class, notes: vec![], dps, party: None, spread: percent(sd(&summary.dps), dps), gain: None, margin: None, summary };
        if let Some(f) = first {
            // Fight by fight, because both had the same fights.
            let gain: Vec<f64> = row.summary.dps.iter().zip(&f.summary.dps).map(|(x, y)| x - y).collect();
            row.gain = percent(mean(&gain), f.dps);
            row.margin = percent(1.96 * sd(&gain) / (gain.len() as f64).sqrt(), f.dps);
        }
        row
    }
}
/// Names, with the file added to those that occur twice.
fn distinct(names: Vec<(&String, &String)>) -> Vec<String> {
    let twice = |n: &String| names.iter().filter(|x| x.0 == n).count() > 1;
    names.iter().map(|(n, file)| if twice(n) { format!("{n} ({file})") } else { n.to_string() }).collect()
}
/// Every build with every rotation of its class, best first. Gains are over the first build with its first rotation.
pub fn compare(set: &Settings, models: &[Model], rotations: &[Rotation]) -> Result<Vec<Row>, String> {
    set.check()?;
    for m in models {
        check_target(set, m)?;
        if !rotations.iter().any(|r| fits(m, r)) {
            return Err(format!("none of these rotations is for {}, a {}", m.name, m.class.label));
        }
        rotations.iter().filter(|r| fits(m, r)).try_for_each(|r| check(m, r))?;
    }
    if let Some(r) = rotations.iter().find(|r| !models.iter().any(|m| fits(m, r))) {
        return Err(format!("{} is for the class {}, and none of these characters is one", r.name, r.class));
    }
    let builds = distinct(models.iter().map(|m| (&m.name, &m.file)).collect());
    let names = distinct(rotations.iter().map(|r| (&r.name, &r.file)).collect());
    let mut rows = vec![];
    let mut others = set.party.as_ref().and_then(|p| p.dps);
    for (m, build) in models.iter().zip(builds) {
        for (r, name) in rotations.iter().zip(&names).filter(|x| fits(m, x.0)) {
            let mut summary = average(set.fights, |i| {
                let length = set.length(i);
                // The gear of the first of your class: the others do not change when you change yours.
                let friends = models.iter().find(|x| x.class.name == m.class.name).unwrap();
                (length, Sim::among(m, friends, set.options(length), set.seed(i)).run(r))
            });
            if summary.damage == 0.0 {
                summary.warnings.push("does no damage at all".into());
            }
            // The others stay the same players whatever you change, so your first build says how good they are.
            let party = match &set.party {
                Some(p) => {
                    let base = others.map_or_else(|| p.without_you(&m.class.name, mean(&summary.dps), mean(&summary.lift)), Ok)?;
                    others = Some(base);
                    summary.dps.iter_mut().zip(&summary.lift).for_each(|(x, lift)| *x += base * lift);
                    Some(base * mean(&summary.lift))
                }
                None => None,
            };
            let notes = notes(m, r).into_iter().chain(no_hands(set, r)).chain(never_cast(set, m, r, &summary)).collect();
            let name = if models.len() > 1 { format!("{build} | {name}") } else { name.clone() };
            rows.push(Row { notes, party, ..Row::new(m.class, name, summary, rows.first()) });
        }
    }
    rows.sort_by(|a, b| b.dps.total_cmp(&a.dps));
    Ok(rows)
}
/// One fight of the full length with every cast on record, and that length.
pub fn one_fight(set: &Settings, m: &Model, r: &Rotation) -> Result<(f64, Outcome), String> {
    set.check()?;
    check_target(set, m)?;
    check(m, r)?;
    let length = set.time;
    Ok((length, Sim::new(m, Options { record: true, ..set.options(length) }, set.seed(0)).run(r)))
}
/// Casts at known times. The warnings are those of the first fight.
pub fn replay(set: &Settings, m: &Model, casts: &[(f64, Skill)]) -> Summary {
    average(set.fights, |i| {
        let mut o = Sim::new(m, set.options(set.time), set.seed(i)).replay(casts);
        if i > 0 {
            o.warnings.clear();
        }
        (set.time, o)
    })
}
