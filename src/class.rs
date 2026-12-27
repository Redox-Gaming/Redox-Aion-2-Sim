//! What a class consists of: its skills, damage sources, buffs, passives and chains, by name.
//! Read from data/<class>/class.toml. Numbers are elsewhere, because patches change those and hardly ever this.
use crate::rules::{AlwaysLine, Damage, Derive, ModDef, ModLine, Names, Need, Num, ProcDef, ProcLine, Stat, StepDef, StepLine, UnlockDef, UnlockLine, VolleyDef, VolleyLine};
use serde::Deserialize;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub struct $name(pub u8);
        impl From<$name> for u8 {
            fn from(x: $name) -> u8 {
                x.0
            }
        }
        impl Id for $name {
            fn new(i: usize) -> Self {
                $name(i as u8)
            }
            fn at(self) -> usize {
                self.0 as usize
            }
        }
    };
}
/// A place in one of a class's lists.
pub trait Id: Copy {
    fn new(i: usize) -> Self;
    fn at(self) -> usize;
}
id!(
    /// A skill of the class at hand.
    Skill
);
id!(
    /// Something of the class at hand that does damage. A skill can have several.
    Src
);
id!(
    /// A buff on you or a debuff on the target.
    Buff
);

/// One value for each skill, source or buff. Only the right kind of id opens it.
#[derive(Clone, Debug, PartialEq)]
pub struct Table<I, T>(Vec<T>, PhantomData<I>);
impl<I: Id, T> Table<I, T> {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn ids(&self) -> impl DoubleEndedIterator<Item = I> + ExactSizeIterator + use<I, T> {
        (0..self.0.len()).map(I::new)
    }
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.0.iter_mut()
    }
    /// A table of the same size.
    pub fn map<U>(&self, f: impl FnMut(I) -> U) -> Table<I, U> {
        Table(self.ids().map(f).collect(), PhantomData)
    }
}
impl<I, T> Default for Table<I, T> {
    fn default() -> Self {
        Table(vec![], PhantomData)
    }
}
impl<I, T> From<Vec<T>> for Table<I, T> {
    fn from(v: Vec<T>) -> Self {
        Table(v, PhantomData)
    }
}
impl<I: Id, T> Index<I> for Table<I, T> {
    type Output = T;
    fn index(&self, i: I) -> &T {
        &self.0[i.at()]
    }
}
impl<I: Id, T> IndexMut<I> for Table<I, T> {
    fn index_mut(&mut self, i: I) -> &mut T {
        &mut self.0[i.at()]
    }
}

/// A time for each skill or buff, for the lookups a fight does all the time: there is room for every id there can be, so none
/// needs a check, which makes fights about a fifth faster than with a `Table`.
#[derive(Clone)]
pub struct Times<I>([f64; 256], PhantomData<I>);
impl<I: Id> Times<I> {
    pub fn new(x: f64) -> Self {
        Times([x; 256], PhantomData)
    }
}
impl<I: Id + Into<u8>> Index<I> for Times<I> {
    type Output = f64;
    fn index(&self, i: I) -> &f64 {
        &self.0[usize::from(i.into())]
    }
}
impl<I: Id + Into<u8>> IndexMut<I> for Times<I> {
    fn index_mut(&mut self, i: I) -> &mut f64 {
        &mut self.0[usize::from(i.into())]
    }
}

pub struct SkillDef {
    /// In every file.
    pub name: String,
    /// As the game shows it.
    pub label: String,
    pub stigma: bool,
    /// The skill whose cooldown it shares: its own, or that of the button it is a version of.
    pub button: Skill,
    /// The skill whose level and specialisations it has: its own, or that of the skill it belongs to.
    pub leader: Skill,
    /// You have it only with this specialisation of that skill.
    pub needs: Option<(Skill, u8)>,
    /// Castable only while this is up.
    pub during: Option<Buff>,
    /// At least so many stacks of it.
    pub stacks: u8,
    /// Casts it can store. One comes back per cooldown.
    pub uses: u8,
    /// Castable only for a moment after another skill opened it.
    pub opened: bool,
    /// Combat speed does not shorten the pause after it.
    pub fixed_gap: bool,
    /// Other skills do not shorten its cooldown.
    pub fixed_cooldown: bool,
    /// What a cast does.
    pub steps: Vec<StepDef>,
    pub unlocks: Vec<UnlockDef>,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Physical,
    Fire,
    Water,
    Earth,
    Wind,
}
/// Who does the damage, which decides what applies to it.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Your own hit.
    Own,
    /// The hit of something you summoned: crits for less, and gets no Front Attack.
    Summon,
    /// Set off by another hit, or late: no Multi-Hit, and sets nothing off itself.
    Triggered,
    /// Damage over time: no luck at all.
    Burn,
}
pub struct SourceDef {
    pub name: String,
    pub label: String,
    pub element: Element,
    pub kind: Kind,
    pub damage: Damage,
    /// Its damage over time is listed as this source.
    pub burns_as: Option<Src>,
    pub volley: Option<VolleyDef>,
    pub always_crit: Option<Need>,
    pub always_multi_hit: Option<Need>,
    pub never_parried: Option<Need>,
    /// Points of Multi-Hit chance.
    pub multi_hit: Option<(Need, f64)>,
}
impl SourceDef {
    /// Your own or summoned hits. Only these set off other effects and Multi-Hit.
    pub fn direct(&self) -> bool {
        matches!(self.kind, Kind::Own | Kind::Summon)
    }
}
pub struct BuffDef {
    pub name: String,
    pub label: String,
    /// The skill it comes from. A condition that asks for the buff asks for this skill.
    pub from: Option<Skill>,
    /// How often it can pile up.
    pub stacks: u8,
    /// Its uptime is worth printing.
    pub show: bool,
}
/// Skills that follow each other on one button.
pub struct Chain {
    /// What rotations call it.
    pub name: String,
    pub steps: Vec<Skill>,
    /// Seconds after a step in which the next one may follow.
    pub window: f64,
    /// The one that fills every gap: `chain` in conditions.
    pub main: bool,
}
pub struct Class {
    pub name: String,
    pub label: String,
    pub skills: Table<Skill, SkillDef>,
    pub sources: Table<Src, SourceDef>,
    pub buffs: Table<Buff, BuffDef>,
    /// The names of its passives, which have a level but no button.
    pub passives: Vec<String>,
    pub chains: Vec<Chain>,
    /// What hits set off, in the order it is tried.
    pub procs: Vec<ProcDef>,
    /// What changes your numbers during a fight.
    pub mods: Vec<ModDef>,
    /// The names in timing.toml that the rules use.
    pub delays: Vec<String>,
    pub derive: Option<Derive>,
}

// ---- the file ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    label: String,
    skills: Vec<SkillLine>,
    sources: Vec<SourceLine>,
    buffs: Vec<BuffLine>,
    #[serde(default)]
    passives: Vec<String>,
    #[serde(default)]
    chains: Vec<ChainLine>,
    #[serde(default)]
    procs: Vec<ProcLine>,
    #[serde(default)]
    mods: Vec<ModLine>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillLine {
    name: String,
    label: String,
    #[serde(default)]
    stigma: bool,
    button: Option<String>,
    level_of: Option<String>,
    needs: Option<Needs>,
    during: Option<String>,
    stacks: Option<u8>,
    uses: Option<u8>,
    #[serde(default)]
    opened: bool,
    #[serde(default)]
    fixed_gap: bool,
    #[serde(default)]
    fixed_cooldown: bool,
    #[serde(default)]
    steps: Vec<StepLine>,
    /// Instead of steps: why a cast does nothing here.
    nothing: Option<String>,
    #[serde(default)]
    unlocks: Vec<UnlockLine>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Needs {
    skill: String,
    spec: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceLine {
    name: String,
    label: String,
    element: Element,
    kind: Kind,
    skill: Option<String>,
    times: Option<Num>,
    share_of: Option<String>,
    share_hits: Option<f64>,
    passive: Option<String>,
    burns_as: Option<String>,
    volley: Option<VolleyLine>,
    always_crit: Option<AlwaysLine>,
    always_multi_hit: Option<AlwaysLine>,
    /// Ignores Block and Evasion.
    never_parried: Option<AlwaysLine>,
    multi_hit: Option<AlwaysLine>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuffLine {
    name: String,
    label: String,
    from: Option<String>,
    stacks: Option<u8>,
    #[serde(default)]
    show: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainLine {
    name: String,
    steps: Vec<String>,
    window: f64,
    #[serde(default)]
    main: bool,
}

impl Class {
    /// From the contents of a class.toml. Every name must be known and used once.
    pub fn parse(text: &str) -> Result<Class, String> {
        let f: File = toml::from_str(text).map_err(|e| format!("class.toml:\n{e}"))?;
        for (what, names) in [
            ("skills", f.skills.iter().map(|x| &x.name).chain(&f.passives).collect::<Vec<_>>()),
            ("sources", f.sources.iter().map(|x| &x.name).collect()),
            ("source labels", f.sources.iter().map(|x| &x.label).collect()),
            ("buffs", f.buffs.iter().map(|x| &x.name).collect()),
        ] {
            if names.is_empty() || names.len() > 200 {
                return Err(format!("class.toml: {} {what}, must be 1 to 200", names.len()));
            }
            if let Some((i, x)) = names.iter().enumerate().find(|(i, x)| names[..*i].contains(x)) {
                return Err(format!("class.toml: {what}: number {} is {x} again", i + 1));
            }
        }
        let place = |names: Vec<&String>, s: &str| names.iter().position(|x| *x == s);
        let skill = |s: &str| place(f.skills.iter().map(|x| &x.name).collect(), s).map(Skill::new);
        let source = |s: &str| place(f.sources.iter().map(|x| &x.name).collect(), s).map(Src::new);
        let buff = |s: &str| place(f.buffs.iter().map(|x| &x.name).collect(), s).map(Buff::new);
        let find = |s: &String| skill(s).ok_or(format!("class.toml: unknown skill {s}"));
        let maybe = |s: &Option<String>| s.as_ref().map(find).transpose();
        // Who shares whose button and level comes first: the rules need it.
        let mut family = vec![];
        for (i, x) in f.skills.iter().enumerate() {
            let button = maybe(&x.button)?.unwrap_or(Skill::new(i));
            family.push((button, maybe(&x.level_of)?.unwrap_or(button)));
        }
        for (x, (button, leader)) in f.skills.iter().zip(&family) {
            // One step, never a longer way: everything looks up only once.
            if family[button.at()].0 != *button || family[leader.at()].1 != *leader {
                return Err(format!("class.toml: {} takes its button or level from a skill that takes its own from another", x.name));
            }
        }
        let leader = |s: Skill| family[s.at()].1;
        let n = Names { skill: &skill, source: &source, buff: &buff, leader: &leader, passives: &f.passives, delays: Default::default() };
        let at = |what: &str, name: &str, e: String| format!("class.toml: {what} {name}: {e}");
        let mut skills = vec![];
        for (i, x) in f.skills.iter().enumerate() {
            let bad = |e| at("skill", &x.name, e);
            let own = Skill::new(i);
            let needs = x.needs.as_ref().map(|n| Ok::<_, String>((find(&n.skill)?, n.spec))).transpose()?;
            if needs.is_some_and(|n| !(1..=5).contains(&n.1)) {
                return Err(bad("needs a specialisation from 1 to 5".into()));
            }
            if x.steps.is_empty() != x.nothing.is_some() {
                return Err(bad("needs `steps`, or `nothing` with the reason".into()));
            }
            if x.steps.len() > 64 {
                return Err(bad("more than 64 steps".into()));
            }
            skills.push(SkillDef {
                name: x.name.clone(),
                label: x.label.clone(),
                stigma: x.stigma,
                button: family[i].0,
                leader: family[i].1,
                needs,
                during: x.during.as_ref().map(|b| buff(b).ok_or(bad(format!("unknown buff {b}")))).transpose()?,
                stacks: x.stacks.unwrap_or(0),
                uses: x.uses.unwrap_or(1),
                opened: x.opened,
                fixed_gap: x.fixed_gap,
                fixed_cooldown: x.fixed_cooldown,
                steps: x.steps.iter().map(|l| n.step(l, Some(own))).collect::<Result<_, _>>().map_err(bad)?,
                unlocks: x.unlocks.iter().map(|l| n.unlock(l, own)).collect::<Result<_, _>>().map_err(bad)?,
            });
        }
        let mut sources = vec![];
        for x in &f.sources {
            let bad = |e| at("source", &x.name, e);
            let damage = match (&x.skill, &x.share_of, &x.passive) {
                (Some(s), None, None) => Damage::Skill(find(s)?, x.times.clone().unwrap_or(Num::Is(1.0))),
                (None, Some(s), None) => Damage::ShareOf(find(s)?, x.share_hits.unwrap_or(1.0)),
                (None, None, Some(s)) if f.passives.contains(s) => Damage::Passive(s.clone()),
                (None, None, None) if x.kind == Kind::Burn => Damage::Listed,
                _ => return Err(bad("needs one of `skill`, `share_of` and `passive`".into())),
            };
            if x.times.is_some() && x.skill.is_none() || x.share_hits.is_some() && x.share_of.is_none() || x.burns_as.is_some() && x.share_of.is_none() {
                return Err(bad("`times` goes with `skill`, `share_hits` and `burns_as` with `share_of`".into()));
            }
            let volley = x.volley.as_ref().map(|v| n.volley(v, x.skill.as_ref().and_then(|s| skill(s)))).transpose().map_err(bad)?;
            let always = |l: &Option<AlwaysLine>| l.as_ref().map(|l| n.always(l)).transpose().map_err(bad);
            sources.push(SourceDef {
                name: x.name.clone(),
                label: x.label.clone(),
                element: x.element,
                kind: x.kind,
                damage,
                burns_as: x.burns_as.as_ref().map(|s| source(s).ok_or(bad(format!("unknown source {s}")))).transpose()?,
                volley,
                always_crit: always(&x.always_crit)?.map(|a| a.0),
                always_multi_hit: always(&x.always_multi_hit)?.map(|a| a.0),
                never_parried: always(&x.never_parried)?.map(|a| a.0),
                multi_hit: always(&x.multi_hit)?,
            });
        }
        let chains = f.chains.iter().map(|x| Ok(Chain { name: x.name.clone(), steps: x.steps.iter().map(find).collect::<Result<_, _>>()?, window: x.window, main: x.main })).collect::<Result<Vec<_>, String>>()?;
        if let Some(x) = chains.iter().find(|x| x.steps.len() < 2) {
            return Err(format!("class.toml: chain {} needs two steps or more", x.name));
        }
        if chains.iter().filter(|x| x.main).count() > 1 {
            return Err("class.toml: only one chain can be the main one".into());
        }
        let buffs = f.buffs.iter().map(|x| Ok(BuffDef { name: x.name.clone(), label: x.label.clone(), from: maybe(&x.from)?, stacks: x.stacks.unwrap_or(1), show: x.show })).collect::<Result<Vec<_>, String>>()?;
        let procs = f.procs.iter().map(|x| n.proc(x).map_err(|e| at("proc", &x.name, e))).collect::<Result<Vec<_>, _>>()?;
        let mods = f.mods.iter().enumerate().map(|(i, x)| n.modifier(x).map_err(|e| at("[[mods]] number", &(i + 1).to_string(), e))).collect::<Result<Vec<_>, _>>()?;
        let delays = n.delays.take();
        let c = Class { name: f.name, label: f.label, skills: skills.into(), sources: sources.into(), buffs: buffs.into(), passives: f.passives, chains, procs, mods, delays, derive: None };
        c.check()?;
        Ok(c)
    }
    /// Whatever a player can choose has to be somewhere in the file, or it would do nothing without a word.
    fn check(&self) -> Result<(), String> {
        let needs = self.needs();
        for s in self.own_level() {
            let missing: Vec<_> = (1..=5u8)
                .filter(|x| !self.skills[s].unlocks.iter().any(|u| u.line.spec == Some(*x)) && !needs.iter().any(|n| [n.spec, n.without].contains(&Some((s, *x)))) && !self.skills.iter().any(|k| k.needs == Some((s, *x))))
                .map(|x| x.to_string())
                .collect();
            if !missing.is_empty() {
                return Err(format!("class.toml: skill {}: nothing says what specialisation {} does", self.skills[s].name, missing.join(", ")));
            }
        }
        for (i, x) in self.chains.iter().enumerate() {
            if let Some(s) = x.steps.iter().find(|s| self.chains[..i].iter().any(|y| y.steps.contains(s))) {
                return Err(format!("class.toml: {} is in two chains", self.skills[*s].name));
            }
        }
        // More stacks than a buff can have would never happen.
        let few = |b: Option<Buff>, n: u8| b.map_or(n > 0, |b| self.buffs[b].stacks < n);
        for x in self.skills.iter() {
            if few(x.during, x.stacks) || x.steps.iter().any(|s| few(s.up, s.stacks.map_or(0, |n| n.0))) {
                return Err(format!("class.toml: skill {}: asks for more stacks than the buff can have", x.name));
            }
            if x.uses == 0 {
                return Err(format!("class.toml: skill {}: uses = 0", x.name));
            }
        }
        if let Some(x) = self.procs.iter().find(|x| x.stacks > 0 && (x.during.is_empty() || x.during.iter().any(|b| few(Some(*b), x.stacks)))) {
            return Err(format!("class.toml: proc {}: asks for more stacks than the buff can have", x.name));
        }
        if let Some(i) = self.mods.iter().position(|x| x.per_stack && (x.during.is_none_or(|b| self.buffs[b].stacks < 2) || x.stats.iter().any(|s| s.0 == Stat::HitTimes))) {
            return Err(format!("class.toml: [[mods]] number {}: per_stack needs a buff with stacks in `during`, and does not go with hit_times", i + 1));
        }
        let opens = |s: Skill| self.skills.iter().flat_map(|k| &k.steps).chain(self.procs.iter().flat_map(|p| &p.then)).any(|x| matches!(x.fx, crate::rules::FxDef::Open(o, ..) if o == s));
        match self.skills.ids().find(|s| self.skills[*s].opened != opens(*s)) {
            Some(s) => Err(format!("class.toml: skill {}: `opened` goes with a step that opens it", self.skills[s].name)),
            None => Ok(()),
        }
    }
    /// Every condition on levels and specialisations in the file.
    fn needs(&self) -> Vec<&Need> {
        let steps = self.skills.iter().flat_map(|x| &x.steps).map(|x| &x.need);
        let sources = self.sources.iter().flat_map(|x| [x.always_crit.as_ref(), x.always_multi_hit.as_ref(), x.never_parried.as_ref(), x.multi_hit.as_ref().map(|m| &m.0), x.volley.as_ref().and_then(|v| v.growth.as_ref()).map(|g| &g.2)]).flatten();
        steps.chain(sources).chain(self.procs.iter().map(|x| &x.need)).chain(self.mods.iter().map(|x| &x.need)).collect()
    }
    /// Every number it takes from the class's files by name.
    pub fn numbers(&self) -> Vec<&str> {
        let steps = self.skills.iter().flat_map(|x| x.steps.iter().flat_map(StepDef::numbers).chain(x.unlocks.iter().flat_map(UnlockDef::numbers)));
        let sources = self.sources.iter().flat_map(|x| {
            let times = if let Damage::Skill(_, t) = &x.damage { Some(t) } else { None };
            times.into_iter().chain(x.volley.as_ref().map(|v| v.hits.number()))
        });
        let mods = self.mods.iter().flat_map(|x| x.stats.iter().map(|s| &s.1));
        let all: Vec<&Num> = steps.chain(sources).chain(self.procs.iter().flat_map(ProcDef::numbers)).chain(mods).collect();
        let changed = self.skills.iter().flat_map(|x| x.unlocks.iter().flat_map(|u| u.adds()));
        all.into_iter().filter_map(|x| if let Num::Named(s) = x { Some(s.as_str()) } else { None }).chain(changed).collect()
    }
    pub fn skill(&self, name: &str) -> Option<Skill> {
        self.skills.ids().find(|s| self.skills[*s].name == name)
    }
    pub fn buff(&self, name: &str) -> Option<Buff> {
        self.buffs.ids().find(|b| self.buffs[*b].name == name)
    }
    /// The chain that fills every gap, if the class has one.
    pub fn main_chain(&self) -> Option<&Chain> {
        self.chains.iter().find(|x| x.main)
    }
    /// The skills that have a level of their own in a character file. The rest are stigmas or follow one of these.
    pub fn own_level(&self) -> impl Iterator<Item = Skill> + '_ {
        self.skills.ids().filter(|s| self.skills[*s].leader == *s && !self.skills[*s].stigma)
    }
    pub fn stigmas(&self) -> impl Iterator<Item = Skill> + '_ {
        self.skills.ids().filter(|s| self.skills[*s].stigma)
    }
}
