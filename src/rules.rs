//! The words a class.toml describes its rules with. Each line is read into a definition with names looked up, and then, for one
//! character, into what the engine runs: levels and specialisations decided, numbers filled in.
//!
//! The list of words is short on purpose. Conditions of a line all have to hold; there is no "or", no nesting and no arithmetic.
//! What does not fit belongs in the class's own code (`Derive`), and a new word is added only when two classes need it.
use crate::class::{Buff, Element, Skill, Src, Table};
use crate::damage::Hit;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Every number of a class by its name: those of its files, and those its code works out.
pub type Numbers = BTreeMap<String, f64>;

/// A number, or the name of one.
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Num {
    Is(f64),
    Named(String),
}
impl Num {
    /// Every name was checked when the files were read.
    pub fn of(&self, n: &Numbers) -> f64 {
        match self {
            Num::Is(x) => *x,
            Num::Named(name) => *n.get(name).unwrap_or_else(|| panic!("no number {name}")),
        }
    }
}

/// The side of the target you hit.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    Front,
    Back,
    #[default]
    Side,
}
impl Facing {
    /// As one bit, so that a rule can ask for any of them at once.
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
}
const ANY_SIDE: u8 = 7;

/// A place in the list of delays that a class uses.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DelayId(pub u8);

// ---- lines as written ----

#[derive(Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct StepLine {
    // One of these.
    land: Option<String>,
    launch: Option<String>,
    burn: Option<String>,
    give: Option<String>,
    end: Option<String>,
    sooner: Option<String>,
    reset: Option<String>,
    open: Option<String>,
    gain_mp: Option<Num>,
    spend: Option<String>,
    // How much or how long.
    share: Option<Num>,
    lasts: Option<Num>,
    until: Option<String>,
    by: Option<Num>,
    /// Stacks to give, 1 if left out.
    add: Option<u8>,
    /// How often an opened skill can be cast, once if left out.
    uses: Option<u8>,
    // When.
    after: Option<String>,
    up: Option<String>,
    down: Option<String>,
    left: Option<Num>,
    /// With `up`: at least and at most so many stacks of it.
    stacks: Option<u8>,
    most: Option<u8>,
    // For whom.
    spec: Option<u8>,
    without_spec: Option<u8>,
    level: Option<i64>,
    of: Option<String>,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ProcLine {
    pub name: String,
    #[serde(default)]
    from: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
    element: Option<Element>,
    #[serde(default)]
    during: Vec<String>,
    /// At least so many stacks of one of them.
    stacks: Option<u8>,
    #[serde(default)]
    on_crit: bool,
    side: Option<Facing>,
    target_hp_above: Option<Num>,
    target_hp_below: Option<Num>,
    every: Option<Num>,
    chance: Option<Num>,
    then: Vec<StepLine>,
    spec: Option<u8>,
    level: Option<i64>,
    of: Option<String>,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ModLine {
    /// Who gets it. What lowers something of the target helps everybody.
    #[serde(default, rename = "for")]
    gets: Gets,
    /// A toggle: your stat screen has it already, at the level the character file says.
    #[serde(default)]
    on_screen: bool,
    during: Option<String>,
    without: Option<String>,
    mp_below: Option<f64>,
    target_hp_below: Option<f64>,
    side: Option<Facing>,
    /// The changes are for each stack of `during`.
    #[serde(default)]
    per_stack: bool,
    #[serde(default)]
    only: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
    element: Option<Element>,
    attack: Option<Num>,
    boost: Option<Num>,
    element_boost: Option<Num>,
    hit_times: Option<Num>,
    double: Option<Num>,
    critical_hit: Option<Num>,
    taken: Option<Num>,
    crit_damage: Option<Num>,
    multi_hit: Option<Num>,
    side_boost: Option<Num>,
    /// Points of Weapon Damage Boost, Perfect, and cooldown reduction for skills cast now.
    weapon: Option<Num>,
    perfect: Option<Num>,
    accuracy: Option<Num>,
    cooldown_reduction: Option<Num>,
    /// % of the target's Defense, below 0 for less of it.
    defense: Option<Num>,
    speed: Option<Num>,
    max_mp: Option<Num>,
    #[serde(default = "one")]
    times: f64,
    spec: Option<u8>,
    without_spec: Option<u8>,
    level: Option<i64>,
    of: Option<String>,
}
fn one() -> f64 {
    1.0
}
/// What a specialisation or a level of a skill changes about numbers, or why it changes nothing here.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct UnlockLine {
    pub spec: Option<u8>,
    pub level: Option<i64>,
    /// Whose numbers. Its own skill's if left out.
    #[serde(default)]
    skills: Vec<String>,
    mp_times: Option<f64>,
    mp_add: Option<f64>,
    cooldown_add: Option<f64>,
    hit_times: Option<f64>,
    hit_percent: Option<Num>,
    charge_faster: Option<f64>,
    /// More uses per cooldown.
    uses_add: Option<u8>,
    /// Skill speed: shortens the pause after it and the `delays`.
    faster: Option<f64>,
    /// Shortens only the `delays`, for something that attacks faster while you do not.
    hits_faster: Option<f64>,
    #[serde(default)]
    delays: Vec<String>,
    /// Adds to numbers.
    #[serde(default)]
    add: BTreeMap<String, Num>,
    /// Works, but was never measured in game: what it does.
    pub unchecked: Option<String>,
    /// Does nothing for damage: what it does. With `note`, the player is told.
    pub no_damage: Option<String>,
    #[serde(default)]
    pub note: bool,
    /// Would change damage, but nobody knows by how much: what it does.
    pub not_built: Option<String>,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct VolleyLine {
    first: String,
    every: Option<String>,
    /// How many, or for how long it goes on hitting, counted from the cast.
    hits: Option<Num>,
    lasts: Option<Num>,
    /// The first hit does this many times its damage, and each one after it `grows` more.
    grows_from: Option<f64>,
    grows: Option<f64>,
    /// Specialisation for the growth.
    spec: Option<u8>,
    burn: Option<String>,
    burn_after: Option<String>,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct AlwaysLine {
    spec: Option<u8>,
    level: Option<i64>,
    of: String,
    #[serde(default)]
    points: f64,
}

// ---- definitions, with names looked up ----

#[derive(Clone, Default, Debug)]
pub struct Need {
    pub spec: Option<(Skill, u8)>,
    pub without: Option<(Skill, u8)>,
    /// A skill or passive by name.
    pub level: Option<(String, i64)>,
}
#[derive(Clone, Debug)]
pub enum Lasts {
    /// As long as the skill's own numbers say.
    Skill,
    For(Num),
    /// Until this delay after the cast.
    Until(DelayId),
}
#[derive(Clone, Debug)]
pub enum FxDef {
    Land(Src, Num),
    Launch(Src),
    Burn(Src, Num),
    /// With how many stacks.
    Give(Buff, Lasts, u8),
    End(Buff),
    /// Takes off so many stacks.
    Spend(Buff, Num),
    Sooner(Skill, Num),
    SoonerAll(Num),
    Reset(Skill),
    /// For how long, and for how many casts.
    Open(Skill, Num, u8),
    Gain(Num),
}
#[derive(Clone, Debug)]
pub struct StepDef {
    pub need: Need,
    pub up: Option<Buff>,
    pub down: Option<Buff>,
    pub left: Num,
    /// Stacks of `up`, from and to.
    pub stacks: Option<(u8, u8)>,
    pub after: Option<DelayId>,
    pub fx: FxDef,
}
pub struct ProcDef {
    pub name: String,
    pub need: Need,
    pub from: Vec<Src>,
    pub except: Vec<Src>,
    pub element: Option<Element>,
    pub during: Vec<Buff>,
    pub stacks: u8,
    pub on_crit: bool,
    pub sides: u8,
    pub target_hp_above: Option<Num>,
    pub target_hp_below: Option<Num>,
    pub every: Option<Num>,
    pub chance: Option<Num>,
    pub then: Vec<StepDef>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stat {
    Attack,
    Boost,
    Element,
    HitTimes,
    Double,
    CriticalHit,
    Taken,
    CritDamage,
    MultiHit,
    SideBoost,
    Weapon,
    Perfect,
    Accuracy,
    Defense,
    Cooldown,
    Speed,
    MaxMp,
}
/// Who gets what a buff gives.
#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Gets {
    #[default]
    You,
    /// Everybody in your party but you.
    Party,
    All,
}
pub struct ModDef {
    pub gets: Gets,
    pub on_screen: bool,
    pub need: Need,
    pub during: Option<Buff>,
    pub without: Option<Buff>,
    pub mp_below: Option<f64>,
    pub target_hp_below: Option<f64>,
    pub sides: u8,
    pub per_stack: bool,
    pub only: Vec<Src>,
    pub except: Vec<Src>,
    pub element: Option<Element>,
    pub stats: Vec<(Stat, Num)>,
    pub times: f64,
}
pub struct UnlockDef {
    pub skill: Skill,
    pub skills: Vec<Skill>,
    pub delays: Vec<DelayId>,
    pub line: UnlockLine,
}
/// How often something hits.
pub enum Hits {
    Count(Num),
    /// Again and again until so many seconds after the cast.
    For(Num),
}
impl Hits {
    pub fn number(&self) -> &Num {
        match self {
            Hits::Count(x) | Hits::For(x) => x,
        }
    }
}
pub struct VolleyDef {
    pub first: DelayId,
    pub every: Option<DelayId>,
    pub hits: Hits,
    pub growth: Option<(f64, f64, Need)>,
    pub burn: Option<(Src, DelayId)>,
}
/// Where a source's damage comes from.
pub enum Damage {
    /// Hits of this skill, this many times as strong.
    Skill(Skill, Num),
    /// A passive's own tooltip.
    Passive(String),
    /// A part of this skill's whole damage. The number is how many of its hits make the whole.
    ShareOf(Skill, f64),
    /// Only lists what the burns of others do.
    Listed,
}

/// Numbers only the class's own code can work out from a character's levels.
#[derive(Clone, Copy)]
pub struct Derive {
    /// Numbers from the files that it reads.
    pub reads: &'static [&'static str],
    pub run: fn(level: &dyn Fn(&str) -> i64, n: &mut Numbers),
}

/// Looks up the names of one class while its file is read.
pub struct Names<'a> {
    pub skill: &'a dyn Fn(&str) -> Option<Skill>,
    pub source: &'a dyn Fn(&str) -> Option<Src>,
    pub buff: &'a dyn Fn(&str) -> Option<Buff>,
    pub leader: &'a dyn Fn(Skill) -> Skill,
    pub passives: &'a [String],
    /// Every delay named so far.
    pub delays: std::cell::RefCell<Vec<String>>,
}
type Res<T> = Result<T, String>;
impl Names<'_> {
    fn skill(&self, s: &str) -> Res<Skill> {
        (self.skill)(s).ok_or(format!("unknown skill {s}"))
    }
    fn source(&self, s: &str) -> Res<Src> {
        (self.source)(s).ok_or(format!("unknown source {s}"))
    }
    fn buff(&self, s: &str) -> Res<Buff> {
        (self.buff)(s).ok_or(format!("unknown buff {s}"))
    }
    fn sources(&self, v: &[String]) -> Res<Vec<Src>> {
        v.iter().map(|x| self.source(x)).collect()
    }
    pub fn delay(&self, s: &str) -> Res<DelayId> {
        let mut all = self.delays.borrow_mut();
        let i = all.iter().position(|x| x == s).unwrap_or_else(|| {
            all.push(s.into());
            all.len() - 1
        });
        u8::try_from(i).map(DelayId).map_err(|_| "more than 256 delays".into())
    }
    /// `of` is the skill whose specialisation or level it is; `own` is the one the line stands under.
    fn need(&self, spec: Option<u8>, without: Option<u8>, level: Option<i64>, of: &Option<String>, own: Option<Skill>) -> Res<Need> {
        if spec.is_none() && without.is_none() && level.is_none() {
            return if of.is_some() { Err("`of` without spec or level".into()) } else { Ok(Need::default()) };
        }
        let passive = of.as_ref().is_some_and(|x| self.passives.contains(x));
        let skill = match of {
            _ if passive => None,
            Some(x) => Some(self.skill(x)?),
            None => own,
        };
        let one = |n: Option<u8>| match (n, skill) {
            (None, _) => Ok(None),
            (Some(n @ 1..=5), Some(s)) => Ok(Some(((self.leader)(s), n))),
            (Some(n), Some(_)) => Err(format!("specialisation {n}, must be from 1 to 5")),
            (Some(_), None) => Err("say with `of` whose specialisation it is".to_string()),
        };
        let level = level.map(|l| of.clone().map(|x| (x, l)).ok_or("say with `of` whose level it is")).transpose()?;
        Ok(Need { spec: one(spec)?, without: one(without)?, level })
    }
    pub fn step(&self, l: &StepLine, own: Option<Skill>) -> Res<StepDef> {
        let share = || l.share.clone().unwrap_or(Num::Is(1.0));
        let by = || l.by.clone().ok_or("needs `by`");
        let mut fx = vec![];
        if let Some(x) = &l.land {
            fx.push(FxDef::Land(self.source(x)?, share()));
        }
        if let Some(x) = &l.launch {
            fx.push(FxDef::Launch(self.source(x)?));
        }
        if let Some(x) = &l.burn {
            fx.push(FxDef::Burn(self.source(x)?, share()));
        }
        if let Some(x) = &l.give {
            let lasts = match (&l.lasts, &l.until, own) {
                (Some(n), None, _) => Lasts::For(n.clone()),
                (None, Some(d), _) if l.after.is_some() => Lasts::Until(self.delay(d)?),
                (None, None, Some(_)) => Lasts::Skill,
                _ => return Err(format!("give {x}: needs `lasts`, or `after` and `until`")),
            };
            fx.push(FxDef::Give(self.buff(x)?, lasts, l.add.unwrap_or(1)));
        }
        if let Some(x) = &l.end {
            fx.push(FxDef::End(self.buff(x)?));
        }
        if let Some(x) = &l.spend {
            fx.push(FxDef::Spend(self.buff(x)?, by()?));
        }
        match &l.sooner {
            Some(x) if x == "all" => fx.push(FxDef::SoonerAll(by()?)),
            Some(x) => fx.push(FxDef::Sooner(self.skill(x)?, by()?)),
            None => {}
        }
        if let Some(x) = &l.reset {
            fx.push(FxDef::Reset(self.skill(x)?));
        }
        if let Some(x) = &l.open {
            fx.push(FxDef::Open(self.skill(x)?, l.lasts.clone().ok_or(format!("open {x}: needs `lasts`"))?, l.uses.unwrap_or(1)));
        }
        if let Some(x) = &l.gain_mp {
            fx.push(FxDef::Gain(x.clone()));
        }
        let (Some(fx), 1) = (fx.pop(), fx.len() + 1) else { return Err("a step does exactly one thing".into()) };
        // These wait for their time; everything else happens at once.
        let waits = matches!(fx, FxDef::Land(..) | FxDef::Burn(..) | FxDef::Give(..));
        if own.is_some() && waits != l.after.is_some() {
            return Err(if waits { "needs `after`".into() } else { "happens at once, so it takes no `after`".into() });
        }
        let used = [(l.share.is_some(), matches!(fx, FxDef::Land(..) | FxDef::Burn(..)), "share"), (l.lasts.is_some(), matches!(fx, FxDef::Give(..) | FxDef::Open(..)), "lasts"), (l.until.is_some(), matches!(fx, FxDef::Give(..)), "until"), (l.by.is_some(), matches!(fx, FxDef::Sooner(..) | FxDef::SoonerAll(..) | FxDef::Spend(..)), "by"), (l.add.is_some(), matches!(fx, FxDef::Give(..)), "add"), (l.uses.is_some(), matches!(fx, FxDef::Open(..)), "uses"), (l.stacks.is_some() || l.most.is_some(), l.up.is_some(), "stacks"), (l.left.is_some(), l.up.is_some() || l.down.is_some(), "left")];
        if let Some(x) = used.iter().find(|x| x.0 && !x.1) {
            return Err(format!("`{}` means nothing here", x.2));
        }
        Ok(StepDef {
            need: self.need(l.spec, l.without_spec, l.level, &l.of, own)?,
            up: l.up.as_ref().map(|x| self.buff(x)).transpose()?,
            down: l.down.as_ref().map(|x| self.buff(x)).transpose()?,
            left: l.left.clone().unwrap_or(Num::Is(0.0)),
            stacks: (l.stacks.is_some() || l.most.is_some()).then(|| (l.stacks.unwrap_or(1), l.most.unwrap_or(u8::MAX))),
            after: l.after.as_ref().map(|x| self.delay(x)).transpose()?,
            fx,
        })
    }
    pub fn proc(&self, l: &ProcLine) -> Res<ProcDef> {
        let then = l.then.iter().map(|x| self.step(x, None)).collect::<Res<Vec<_>>>()?;
        if then.is_empty() || then.iter().any(|x| x.after.is_some() || matches!(x.fx, FxDef::Launch(_) | FxDef::Burn(..)) || x.up.is_some() || x.down.is_some()) {
            return Err("`then` needs effects that happen at once and ask for nothing; conditions belong to the proc".into());
        }
        Ok(ProcDef {
            name: l.name.clone(),
            need: self.need(l.spec, None, l.level, &l.of, None)?,
            from: self.sources(&l.from)?,
            except: self.sources(&l.except)?,
            element: l.element,
            during: l.during.iter().map(|x| self.buff(x)).collect::<Res<_>>()?,
            stacks: l.stacks.unwrap_or(0),
            on_crit: l.on_crit,
            sides: l.side.map_or(ANY_SIDE, Facing::bit),
            target_hp_above: l.target_hp_above.clone(),
            target_hp_below: l.target_hp_below.clone(),
            every: l.every.clone(),
            chance: l.chance.clone(),
            then,
        })
    }
    pub fn modifier(&self, l: &ModLine) -> Res<ModDef> {
        let all = [
            (Stat::Attack, &l.attack),
            (Stat::Boost, &l.boost),
            (Stat::Element, &l.element_boost),
            (Stat::HitTimes, &l.hit_times),
            (Stat::Double, &l.double),
            (Stat::CriticalHit, &l.critical_hit),
            (Stat::Taken, &l.taken),
            (Stat::CritDamage, &l.crit_damage),
            (Stat::MultiHit, &l.multi_hit),
            (Stat::SideBoost, &l.side_boost),
            (Stat::Weapon, &l.weapon),
            (Stat::Perfect, &l.perfect),
            (Stat::Accuracy, &l.accuracy),
            (Stat::Defense, &l.defense),
            (Stat::Cooldown, &l.cooldown_reduction),
            (Stat::Speed, &l.speed),
            (Stat::MaxMp, &l.max_mp),
        ];
        let stats: Vec<_> = all.into_iter().filter_map(|(s, x)| x.clone().map(|x| (s, x))).collect();
        if stats.is_empty() {
            return Err("changes nothing".into());
        }
        let yours = stats.iter().any(|x| matches!(x.0, Stat::Speed | Stat::MaxMp | Stat::Cooldown));
        if yours && (l.element.is_some() || !l.only.is_empty() || !l.except.is_empty() || l.mp_below.is_some() || l.target_hp_below.is_some() || l.side.is_some()) {
            return Err("speed, max_mp and cooldown_reduction are yours, not a hit's, and cannot depend on MP or the target".into());
        }
        let one_hit = |x: &Stat| matches!(x, Stat::Element | Stat::HitTimes | Stat::SideBoost | Stat::MaxMp);
        if l.gets != Gets::You && (l.element.is_some() || !l.only.is_empty() || !l.except.is_empty() || l.mp_below.is_some() || l.target_hp_below.is_some() || l.side.is_some() || stats.iter().any(|x| one_hit(&x.0))) {
            return Err("what the party gets counts for all of its hits".into());
        }
        if l.on_screen && (l.during.is_some() || l.level.is_none() || !stats.iter().all(|x| matches!(x.0, Stat::Boost | Stat::CriticalHit | Stat::CritDamage | Stat::Perfect | Stat::Accuracy))) {
            return Err("on_screen goes with a level, without `during`, for boost, critical_hit, crit_damage, perfect and accuracy".into());
        }
        Ok(ModDef {
            gets: l.gets,
            on_screen: l.on_screen,
            need: self.need(l.spec, l.without_spec, l.level, &l.of, None)?,
            during: l.during.as_ref().map(|x| self.buff(x)).transpose()?,
            without: l.without.as_ref().map(|x| self.buff(x)).transpose()?,
            mp_below: l.mp_below,
            target_hp_below: l.target_hp_below,
            sides: l.side.map_or(ANY_SIDE, Facing::bit),
            per_stack: l.per_stack,
            only: self.sources(&l.only)?,
            except: self.sources(&l.except)?,
            element: l.element,
            stats,
            times: l.times,
        })
    }
    pub fn unlock(&self, l: &UnlockLine, own: Skill) -> Res<UnlockDef> {
        match (l.spec, l.level) {
            (Some(1..=5), None) | (None, Some(1..)) => {}
            _ => return Err("an unlock needs a spec from 1 to 5 or a level".into()),
        }
        let changes = l.mp_times.is_some() || l.mp_add.is_some() || l.cooldown_add.is_some() || l.hit_times.is_some() || l.hit_percent.is_some() || l.charge_faster.is_some() || l.faster.is_some() || l.hits_faster.is_some() || l.uses_add.is_some() || !l.add.is_empty();
        if changes == (l.no_damage.is_some() || l.not_built.is_some()) && l.unchecked.is_none() {
            return Err("an unlock either changes something or says why not".into());
        }
        let words = u8::from(l.faster.is_some()) + u8::from(l.hits_faster.is_some());
        if words > 1 || words == 0 && !l.delays.is_empty() || l.hits_faster.is_some() && l.delays.is_empty() {
            return Err("`delays` go with one of `faster` and `hits_faster`; the second needs them".into());
        }
        let skills = if l.skills.is_empty() { vec![own] } else { l.skills.iter().map(|x| self.skill(x)).collect::<Res<_>>()? };
        Ok(UnlockDef { skill: own, skills, delays: l.delays.iter().map(|x| self.delay(x)).collect::<Res<_>>()?, line: l.clone() })
    }
    pub fn volley(&self, l: &VolleyLine, own: Option<Skill>) -> Res<VolleyDef> {
        let growth = match (l.grows_from, l.grows) {
            (Some(a), Some(b)) => Some((a, b, self.need(l.spec, None, None, &None, own)?)),
            (None, None) if l.spec.is_none() => None,
            _ => return Err("volley: `grows_from` and `grows` belong together".into()),
        };
        let burn = match (&l.burn, &l.burn_after) {
            (Some(s), Some(d)) => Some((self.source(s)?, self.delay(d)?)),
            (None, None) => None,
            _ => return Err("volley: `burn` and `burn_after` belong together".into()),
        };
        let hits = match (&l.hits, &l.lasts) {
            (Some(x), None) => Hits::Count(x.clone()),
            (None, Some(x)) if l.every.is_some() => Hits::For(x.clone()),
            _ => return Err("volley: needs `hits`, or `every` and `lasts`".into()),
        };
        Ok(VolleyDef { first: self.delay(&l.first)?, every: l.every.as_ref().map(|x| self.delay(x)).transpose()?, hits, growth, burn })
    }
    pub fn always(&self, l: &AlwaysLine) -> Res<(Need, f64)> {
        Ok((self.need(l.spec, None, l.level, &Some(l.of.clone()), None)?, l.points))
    }
}

// ---- for one character ----

#[derive(Clone, Copy)]
pub enum Fx {
    /// A hit, with its share of the source's usual damage.
    Land(Src, f64),
    /// A summon or projectile, which reads your buffs a moment after the cast.
    Launch(Src),
    Burn(Src, f64),
    Give(Buff, f64, u8),
    /// Until this delay after the cast.
    GiveUntil(Buff, DelayId),
    End(Buff),
    Spend(Buff, u8),
    Sooner(Skill, f64),
    SoonerAll(f64),
    Reset(Skill),
    Open(Skill, f64, u8),
    Gain(f64),
}
/// What the buffs must look like at the cast.
#[derive(Clone, Copy, Default)]
pub struct If {
    /// It has at least this much left.
    pub up: Option<(Buff, f64)>,
    /// Stacks of that, from and to.
    pub stacks: Option<(u8, u8)>,
    pub down: Option<(Buff, f64)>,
}
#[derive(Clone)]
pub struct Step {
    pub when: If,
    pub after: Option<DelayId>,
    pub fx: Fx,
}
/// Something that hits set off.
#[derive(Clone)]
pub struct Proc {
    /// Its place among all of them, for the time it may come again.
    pub id: usize,
    /// One of these must be up, unless there are none.
    pub during: Vec<Buff>,
    /// At least so many stacks of it. 0 = does not matter.
    pub stacks: u8,
    /// Only a crit does it.
    pub on_crit: bool,
    /// One bit for each side it works from.
    pub sides: u8,
    pub target_hp_above: Option<f64>,
    pub target_hp_below: Option<f64>,
    pub every: Option<f64>,
    /// Rolled last, and only if there is one: fights with the same seed must stay the same.
    pub chance: Option<f64>,
    pub then: Vec<Fx>,
}
/// Not real buffs. A class has at most 200, so these places are free.
pub const ALWAYS_UP: Buff = Buff(255);
pub const NEVER_UP: Buff = Buff(254);
/// Something that changes a stat while it holds.
#[derive(Clone)]
pub struct Mod {
    pub stat: Stat,
    /// `ALWAYS_UP` and `NEVER_UP` if it does not depend on one: asking without exceptions is faster.
    pub during: Buff,
    pub without: Buff,
    pub mp_below: f64,
    pub target_hp_below: f64,
    pub sides: u8,
    pub per_stack: bool,
    pub x: f64,
}
#[derive(Clone)]
pub struct Volley {
    pub first: DelayId,
    pub every: Option<DelayId>,
    pub hits: u32,
    /// Damage of the first hit, and how much each next one adds, as multipliers.
    pub growth: Option<(f64, f64)>,
    pub burn: Option<(Src, DelayId)>,
}
#[derive(Clone)]
pub struct Burn {
    pub listed: Src,
    pub tick: Hit,
    pub ticks: u32,
    /// Seconds between two of them.
    pub every: f64,
}
/// Luck that a source has whatever your stats say.
#[derive(Clone, Default)]
pub struct Fate {
    pub always_crit: bool,
    pub always_multi: bool,
    pub never_parried: bool,
    /// Points of Multi-Hit.
    pub multi_hit: f64,
}
/// All that decides whether a skill can be cast, in one place: a fight asks for every line of a rotation a hundred times a second.
#[derive(Clone, Copy)]
pub struct Gate {
    /// You have it.
    pub yours: bool,
    /// Only after another skill opened it.
    pub opened: bool,
    /// The skill whose cooldown it shares.
    pub button: Skill,
    pub during: Option<Buff>,
    /// At least so many stacks of it.
    pub stacks: u8,
    /// Casts it can store. One comes back per cooldown.
    pub uses: u8,
    /// The chain it is in, and its place there.
    pub chain: Option<(u8, u8)>,
    pub mp: f64,
    /// Combat speed does not shorten the pause after it.
    pub fixed_gap: bool,
}
/// The rules of a class for one character.
#[derive(Default)]
pub struct Rules {
    pub gates: Table<Skill, Gate>,
    /// The steps of each chain that you have, and which chain is the main one. Copied from the class because a fight asks all the time.
    pub chains: Vec<Vec<Skill>>,
    pub main_chain: Option<usize>,
    pub steps: Table<Skill, Vec<Step>>,
    /// One hit of each source.
    pub hits: Table<Src, Hit>,
    pub volleys: Table<Src, Option<Volley>>,
    pub burns: Table<Src, Option<Burn>>,
    pub fates: Table<Src, Fate>,
    /// What a hit of each source can set off, in the order it is tried.
    pub procs: Table<Src, Vec<Proc>>,
    pub proc_count: usize,
    /// A crit of this source sets something off, so it has to be rolled even when luck is averaged out.
    pub crit_matters: Table<Src, bool>,
    /// Something asks for the target's HP.
    pub hp_matters: bool,
    pub max_stacks: Table<Buff, u8>,
    /// What counts for a hit when it reads your buffs, when it lands, and for its base damage.
    pub reading: Table<Src, Vec<Mod>>,
    pub landing: Table<Src, Vec<Mod>>,
    pub scaling: Table<Src, Vec<Mod>>,
    pub speed: Vec<Mod>,
    pub max_mp: Vec<Mod>,
    pub cooldown: Vec<Mod>,
    /// What the rest of your party gets.
    pub party: Vec<Mod>,
}
impl Fx {
    /// `part` is how much of its button's full strength this version of a skill has.
    pub fn new(d: &FxDef, n: &Numbers, part: f64, skill_lasts: f64) -> Fx {
        match d {
            FxDef::Land(s, x) => Fx::Land(*s, part * x.of(n)),
            FxDef::Launch(s) => Fx::Launch(*s),
            FxDef::Burn(s, x) => Fx::Burn(*s, part * x.of(n)),
            FxDef::Give(b, Lasts::Skill, add) => Fx::Give(*b, skill_lasts, *add),
            FxDef::Give(b, Lasts::For(x), add) => Fx::Give(*b, x.of(n), *add),
            FxDef::Give(b, Lasts::Until(d), _) => Fx::GiveUntil(*b, *d),
            FxDef::Spend(b, x) => Fx::Spend(*b, x.of(n) as u8),
            FxDef::End(b) => Fx::End(*b),
            FxDef::Sooner(s, x) => Fx::Sooner(*s, x.of(n)),
            FxDef::SoonerAll(x) => Fx::SoonerAll(x.of(n)),
            FxDef::Reset(s) => Fx::Reset(*s),
            FxDef::Open(s, x, uses) => Fx::Open(*s, x.of(n), *uses),
            FxDef::Gain(x) => Fx::Gain(x.of(n)),
        }
    }
}
impl StepDef {
    /// Every number it names.
    pub fn numbers(&self) -> Vec<&Num> {
        let own = match &self.fx {
            FxDef::Land(_, x) | FxDef::Burn(_, x) | FxDef::Give(_, Lasts::For(x), _) | FxDef::Spend(_, x) | FxDef::Sooner(_, x) | FxDef::SoonerAll(x) | FxDef::Open(_, x, _) | FxDef::Gain(x) => Some(x),
            _ => None,
        };
        own.into_iter().chain([&self.left]).collect()
    }
}
impl ProcDef {
    pub fn numbers(&self) -> Vec<&Num> {
        [&self.target_hp_above, &self.target_hp_below, &self.every, &self.chance].into_iter().flatten().chain(self.then.iter().flat_map(StepDef::numbers)).collect()
    }
    pub fn counts_for(&self, s: Src, element: Element) -> bool {
        (self.from.is_empty() || self.from.contains(&s)) && !self.except.contains(&s) && self.element.is_none_or(|e| e == element)
    }
}
impl ModDef {
    pub fn counts_for(&self, s: Src, element: Element) -> bool {
        (self.only.is_empty() || self.only.contains(&s)) && !self.except.contains(&s) && self.element.is_none_or(|e| e == element)
    }
    /// Its changes to these stats.
    pub fn changes(&self, stats: &[Stat], n: &Numbers) -> Vec<Mod> {
        let mine = self.stats.iter().filter(|x| stats.contains(&x.0));
        mine.map(|(stat, x)| Mod { stat: *stat, during: self.during.unwrap_or(ALWAYS_UP), without: self.without.unwrap_or(NEVER_UP), mp_below: self.mp_below.unwrap_or(f64::INFINITY), target_hp_below: self.target_hp_below.unwrap_or(f64::INFINITY), sides: self.sides, per_stack: self.per_stack, x: x.of(n) * self.times }).collect()
    }
}
impl UnlockDef {
    pub fn numbers(&self) -> Vec<&Num> {
        self.line.hit_percent.iter().chain(self.line.add.values()).collect()
    }
    /// Numbers it adds to.
    pub fn adds(&self) -> impl Iterator<Item = &str> {
        self.line.add.keys().map(String::as_str)
    }
    pub fn add_to(&self, n: &mut Numbers) {
        for (name, x) in &self.line.add {
            let x = x.of(n);
            *n.get_mut(name).unwrap_or_else(|| panic!("no number {name}")) += x;
        }
    }
    /// What it does to one of its skills' numbers.
    pub fn change(&self, mp: &mut f64, cooldown: &mut f64, charge: &mut f64, hit: &mut Hit, n: &Numbers) {
        let l = &self.line;
        if let Some(x) = l.mp_times {
            *mp *= x;
        }
        if let Some(x) = l.mp_add {
            *mp += x;
        }
        if let Some(x) = l.cooldown_add {
            *cooldown += x;
        }
        if let Some(x) = l.charge_faster {
            *charge *= 1.0 / x;
        }
        if let Some(x) = l.hit_times {
            *hit = hit.times(x);
        }
        if let Some(x) = &l.hit_percent {
            *hit = hit.times(1.0 + x.of(n) / 100.0);
        }
    }
    pub fn uses(&self) -> u8 {
        self.line.uses_add.unwrap_or(0)
    }
    pub fn faster(&self) -> Option<f64> {
        self.line.faster
    }
    pub fn hits_faster(&self) -> Option<f64> {
        self.line.hits_faster
    }
}
impl DelayId {
    /// Its place in the list.
    pub fn at(self) -> usize {
        self.0 as usize
    }
}
