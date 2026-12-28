//! One fight: a queue of timed events, and a decision whenever something can be cast.
use crate::class::{Buff, Kind, Skill, SourceDef, Src, Table, Times};
use crate::config::{real_cooldown, Delay, Model, Side};
use crate::damage::{Hit, Luck, MultiHit, Power};
use crate::party::Gains;
use crate::rules::{ALWAYS_UP, Burn, DelayId, Facing, Fx, Gate, If, Mod, Stat, Step};
use crate::rotation::{Action, Line, Rotation, Var};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy)]
enum Ev {
    /// A hit lands: its damage with the buffs locked in earlier, if any, and its share of the usual damage.
    Hit(Src, Option<f64>, f64),
    /// A summon or projectile reads your buffs; its hits follow. With the time of the cast, and
    /// how much slower than the reference speed it was.
    Launch(Src, f64, f64),
    /// The dummy refills if it is down to 1 HP.
    Refill,
    /// The clock starts now, if no damage has started it yet.
    Clock,
    BuffOn(Buff, f64, u8),
    BuffOff(Buff),
    /// A burn starts and replaces the older one of its source. Its ticks keep the damage locked in
    /// earlier, or else lock in your buffs now. The last f64 is its share of the usual damage.
    BurnStart(Src, Option<f64>, f64),
    /// A tick of the source's burn with this number, with its damage.
    Burn(Src, u32, f64),
}
struct Timed {
    t: f64,
    seq: u32,
    ev: Ev,
}
impl PartialEq for Timed {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Timed {}
impl PartialOrd for Timed {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Timed {
    // Reversed, so the heap gives the earliest event first.
    fn cmp(&self, o: &Self) -> Ordering {
        o.t.total_cmp(&self.t).then(o.seq.cmp(&self.seq))
    }
}

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x1234_5678_9ABC_DEF0)
    }
    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    /// From 0 up to 1.
    pub fn f(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// With `from_hit`, longest time before the clock starts that may be used to prepare, in seconds.
pub const PREPARE: f64 = 3.0;
/// Seconds between two looks at the priority list.
const STEP: f64 = 0.01;
#[derive(Clone, Copy)]
pub struct Options {
    /// Seconds on the clock.
    pub length: f64,
    /// Roll crit, Double, Perfect and Multi-Hit for real instead of using their average.
    pub luck: bool,
    /// Target HP falls evenly from 100% to this by the end.
    pub end_hp: f64,
    pub record: bool,
    /// Model the training dummy's tiny HP pool, which cuts burns short and blocks Vitality Evaporation.
    pub dummy: bool,
    /// The clock starts at the first damage, but at most PREPARE seconds after the first cast.
    pub from_hit: bool,
    /// Stand next to the target instead of at range: projectiles have no way to fly.
    pub close: bool,
    /// Shares of the time, from 0 to 1, in which you hit from the front and from behind. The rest is from the side.
    pub front: f64,
    pub back: f64,
    /// Seconds a person needs, on average, to press what a `by hand` line asks for.
    pub late: f64,
}
#[derive(Clone, Default)]
pub struct Outcome {
    pub damage: f64,
    pub by: Table<Src, f64>,
    pub hits: Table<Src, u32>,
    /// Damage before crit, Double, Perfect and Multi-Hit.
    pub neutral: Table<Src, f64>,
    pub casts: Table<Skill, u32>,
    pub uptime: Table<Buff, f64>,
    pub min_mp: f64,
    pub idle: f64,
    /// How many times its usual damage the rest of your party did on average.
    pub lift: f64,
    /// Every cast, with the buff it used up, if any.
    pub log: Vec<(f64, Skill, Option<Buff>)>,
    pub warnings: Vec<String>,
}

const NEVER: f64 = f64::NEG_INFINITY;
static NO_SIDE: Side = Side { attack: 0.0, damage_boost: 0.0, critical_hit: 0.0, facing: Facing::Side };
/// What rules about a hit can ask for besides buffs: MP and the target's HP in %, and the side as a bit.
struct Now {
    mp: f64,
    target_hp: f64,
    side: u8,
}

pub struct Sim<'a> {
    m: &'a Model,
    /// Whose gear the rest of your party has.
    friends: &'a Model,
    o: Options,
    /// For where you stand.
    delays: Vec<Delay>,
    /// Separate streams keep timing the same whatever the procs roll.
    rng: Rng,
    gap_rng: Rng,
    hand_rng: Rng,
    /// For each line of the list that is pressed by hand and could be cast: its skill, and when the press comes.
    /// Empty if nothing comes late.
    hands: Vec<Option<(Skill, f64)>>,
    /// Seconds since you could first cast.
    t: f64,
    /// When the clock started, and when the fight ends.
    start: f64,
    end: f64,
    seq: u32,
    q: BinaryHeap<Timed>,
    until: Times<Buff>,
    since: Table<Buff, f64>,
    ready: Times<Skill>,
    /// The step of each chain that is due, and until when. After that it is the first one.
    chains: Vec<(usize, f64)>,
    /// Until when each skill that another one opens is open.
    opened: Times<Skill>,
    /// And from when.
    opens: Times<Skill>,
    /// And for how many casts.
    casts_left: Table<Skill, u8>,
    /// Of each buff. Means nothing while it is not up.
    stacks: Table<Buff, u8>,
    last: Option<(Skill, f64, f64, f64)>, // skill, time, speed, jitter
    mp: f64,
    mp_time: f64,
    /// How many burns each source has started. Only the newest one ticks.
    burns: Table<Src, u32>,
    /// When each effect that hits set off may come again.
    next: Vec<f64>,
    /// No damage yet, and the clock is waiting for it.
    waiting: bool,
    seed: u64,
    dummy_hp: f64,
    /// How much your party is lifted now, since when, and what that came to before.
    lift: f64,
    lift_since: f64,
    lift_sum: f64,
    pub r: Outcome,
}

impl<'a> Sim<'a> {
    pub fn new(m: &'a Model, o: Options, seed: u64) -> Self {
        Sim::among(m, m, o, seed)
    }
    /// The rest of the party has the gear of `friends`, whatever you change about yourself.
    pub fn among(m: &'a Model, friends: &'a Model, o: Options, seed: u64) -> Self {
        let c = m.class;
        let mut s = Sim {
            m,
            friends,
            o,
            delays: m.delays.iter().map(|d| if o.close { d.close() } else { *d }).collect(),
            waiting: o.from_hit,
            seed,
            rng: Rng::new(seed),
            gap_rng: Rng::new(seed ^ 0xABCDEF),
            hand_rng: Rng::new(seed ^ 0x00FE_DCBA_9876),
            hands: vec![],
            t: 0.0,
            start: 0.0,
            end: o.length + if o.from_hit { PREPARE } else { 0.0 },
            seq: 0,
            q: BinaryHeap::new(),
            until: Times::new(NEVER),
            since: c.buffs.map(|_| NEVER),
            ready: Times::new(0.0),
            chains: vec![(0, NEVER); c.chains.len()],
            opened: Times::new(NEVER),
            opens: Times::new(NEVER),
            casts_left: c.skills.map(|_| 0),
            stacks: c.buffs.map(|_| 0),
            last: None,
            mp: m.stats.max_mp,
            mp_time: 0.0,
            burns: c.sources.map(|_| 0),
            next: vec![0.0; m.rules.proc_count],
            dummy_hp: m.g.dummy_hp,
            lift: 1.0,
            lift_since: 0.0,
            lift_sum: 0.0,
            r: Outcome {
                by: c.sources.map(|_| 0.0),
                hits: c.sources.map(|_| 0),
                neutral: c.sources.map(|_| 0.0),
                casts: c.skills.map(|_| 0),
                uptime: c.buffs.map(|_| 0.0),
                min_mp: m.stats.max_mp,
                ..Default::default()
            },
        };
        s.until[ALWAYS_UP] = f64::INFINITY;
        s.lift = s.lift_now();
        // Skills with several uses start with all of them.
        for k in c.skills.ids().filter(|k| m.rules.gates[*k].uses > 1) {
            s.ready[k] = -s.stored(k);
        }
        if o.dummy {
            let first = s.rng.f() * m.g.dummy_refill_every;
            s.at(first, Ev::Refill);
        }
        if o.from_hit {
            s.at(PREPARE, Ev::Clock);
        }
        s
    }
    fn at(&mut self, t: f64, ev: Ev) {
        self.seq += 1;
        self.q.push(Timed { t, seq: self.seq, ev });
    }
    fn up(&self, b: Buff) -> bool {
        self.until[b] > self.t
    }
    /// How many stacks of it are up.
    fn stacks(&self, b: Buff) -> u8 {
        if self.up(b) {
            self.stacks[b]
        } else {
            0
        }
    }
    /// Seconds it takes to get back all uses of a skill but one.
    fn stored(&self, k: Skill) -> f64 {
        f64::from(self.m.rules.gates[k].uses - 1) * self.m.cooldown[k]
    }
    /// Starts a buff or adds to it. Every stack lasts as long as the newest.
    fn set(&mut self, b: Buff, dur: f64, add: u8) {
        let i = b;
        self.settle();
        self.stacks[b] = self.stacks(b).saturating_add(add).min(self.m.rules.max_stacks[b]);
        if !self.up(b) {
            self.since[i] = self.t;
        } else {
            // Close the running stretch so uptime never counts twice.
            self.r.uptime[i] += self.t - self.since[i];
            self.since[i] = self.t;
        }
        // The stretch before an expiry is added here; the rest at finish or next set.
        self.until[i] = self.t + dur;
        self.at(self.t + dur, Ev::BuffOff(b));
        self.lift = self.lift_now();
    }
    fn end(&mut self, b: Buff) {
        let i = b;
        self.settle();
        if self.since[i] != NEVER {
            self.r.uptime[i] += self.t.min(self.until[i]) - self.since[i];
            self.since[i] = NEVER;
        }
        self.until[i] = NEVER;
        self.lift = self.lift_now();
    }
    /// Counts what your party did up to now, before something changes it.
    fn settle(&mut self) {
        self.lift_sum += self.lift * (self.t - self.lift_since);
        self.lift_since = self.t;
    }
    /// How many times its usual damage the rest of your party does with what it has from you now.
    fn lift_now(&self) -> f64 {
        let party = &self.m.rules.party;
        if party.is_empty() {
            return 1.0;
        }
        let mut gains = Gains::default();
        for x in party.iter().filter(|x| self.up(x.during) && !self.up(x.without)) {
            gains.add(x.stat, self.worth(x));
        }
        self.friends.lift(&gains)
    }
    /// Uptime counts from here, and `end` no longer allows for preparation.
    fn start_clock(&mut self) {
        if !self.waiting {
            return;
        }
        self.waiting = false;
        self.start = self.t;
        self.end = self.t + self.o.length;
        self.r.uptime.iter_mut().for_each(|x| *x = 0.0);
        (self.lift_sum, self.lift_since) = (0.0, self.t);
        for x in self.since.iter_mut().filter(|x| **x != NEVER) {
            *x = self.t;
        }
    }
    /// Seconds on the clock.
    fn time(&self) -> f64 {
        if self.waiting {
            0.0
        } else {
            self.t - self.start
        }
    }
    pub fn target_hp(&self) -> f64 {
        100.0 - (100.0 - self.o.end_hp) * (self.time() / self.o.length).min(1.0)
    }
    /// What rules about a hit can ask for besides buffs.
    #[inline]
    fn now_with(&self, side: &Side) -> Now {
        Now { mp: self.mp_pct(), side: side.facing.bit(), target_hp: if self.m.rules.hp_matters { self.health() } else { 0.0 } }
    }
    /// The target's HP in %.
    fn health(&self) -> f64 {
        if self.o.dummy {
            100.0 * self.dummy_hp / self.m.g.dummy_hp
        } else {
            self.target_hp()
        }
    }
    /// Whether something that changes a stat holds now.
    #[inline]
    fn holds(&self, x: &Mod, now: &Now) -> bool {
        self.up(x.during) & !self.up(x.without) & (now.mp < x.mp_below) & (now.target_hp < x.target_hp_below) & (now.side & x.sides != 0)
    }
    /// How much it changes the stat.
    #[inline]
    fn worth(&self, x: &Mod) -> f64 {
        if x.per_stack {
            x.x * f64::from(self.stacks[x.during])
        } else {
            x.x
        }
    }
    /// A stat of yours with everything that adds to it now.
    fn with(&self, stat: f64, mods: &[Mod]) -> f64 {
        mods.iter().filter(|x| self.up(x.during) & !self.up(x.without)).fold(stat, |sum, x| sum + self.worth(x))
    }
    fn max_mp(&self) -> f64 {
        self.with(self.m.stats.max_mp, &self.m.rules.max_mp)
    }
    fn mp_pct(&self) -> f64 {
        100.0 * self.mp / self.max_mp()
    }
    fn gain_mp(&mut self, x: f64) {
        self.mp = (self.mp + x).clamp(0.0, self.max_mp());
        self.r.min_mp = self.r.min_mp.min(self.mp);
    }

    // ---- damage ----

    /// What the side you hit from adds now. Every 10 s have the wanted shares of front and back, starting at a random point of
    /// their round, so that the target does not turn in step with your cooldowns.
    #[inline]
    fn side(&self, s: &SourceDef) -> &'a Side {
        // What you summoned has no front and back.
        if s.kind == Kind::Summon {
            return &NO_SIDE;
        }
        if self.o.front >= 1.0 {
            return &self.m.front;
        }
        self.turning_side()
    }
    #[cold]
    fn turning_side(&self) -> &'a Side {
        const ROUND: f64 = 10.0;
        let round = (self.t / ROUND).floor();
        let start = Rng::new(self.seed ^ (round as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93)).f();
        match (self.t / ROUND + start).fract() {
            x if x < self.o.front => &self.m.front,
            x if x < self.o.front + self.o.back => &self.m.back,
            _ => &NO_SIDE,
        }
    }

    /// Damage of a hit or tick that reads your buffs now.
    fn damage(&self, s: Src, mut hit: Hit) -> f64 {
        let m = self.m;
        let source = &m.class.sources[s];
        let side = self.side(source);
        let now = self.now_with(side);
        let (mut increase, mut boost, mut element) = (m.stats.attack_increase, m.stats.pve_damage_boost + m.stats.damage_boost, m.element[s]);
        let (mut side_boost, mut weapon, mut defense) = (side.damage_boost, 0.0, 0.0);
        for x in m.rules.reading[s].iter().filter(|x| self.holds(x, &now)) {
            *match x.stat {
                Stat::Attack => &mut increase,
                Stat::Boost => &mut boost,
                Stat::SideBoost => &mut side_boost,
                Stat::Weapon => &mut weapon,
                Stat::Defense => &mut defense,
                _ => &mut element,
            } += self.worth(x);
        }
        if defense != 0.0 {
            // It has lost what the full Defense takes; give back the difference. Nothing happens where only that loss is known.
            let loss = |raw: f64| (raw - m.penetration).max(0.0) / 10.0;
            hit.flat += (loss(m.raw_defense) - loss(m.raw_defense * (1.0 + defense / 100.0))) * hit.guard;
        }
        Power {
            // Weapon Damage Boost and the shard only raise the attack that comes from gear.
            gear: m.stats.gear_attack * (m.weapon + weapon / 100.0) * if source.direct() { m.shard } else { 1.0 },
            other: m.other_attack,
            increase,
            pve: m.stats.pve_attack,
            side: side.attack,
            lost: m.g.target_defense_attack,
            boost,
            side_boost,
            element,
        }
        .damage(hit)
    }
    /// x: its damage with your buffs, before what the target and luck do to it.
    /// Whether it was a crit. With average luck only sources whose crits set something off have crits, and the damage is the same.
    fn deal(&mut self, s: Src, mut x: f64) -> bool {
        self.start_clock();
        let m = self.m;
        let g = &m.g;
        let source = &m.class.sources[s];
        let burn = source.kind == Kind::Burn;
        let side = self.side(source);
        let now = self.now_with(side);
        let (mut double, mut critical_hit, mut crit_damage, mut multi_hit) = (m.double, m.critical_hit, m.stats.crit_damage_boost, m.multi_hit);
        let (mut perfect, mut accuracy) = (m.perfect, m.accuracy);
        for k in m.rules.landing[s].iter().filter(|k| self.holds(k, &now)) {
            let worth = self.worth(k);
            match k.stat {
                Stat::Double => double += worth,
                Stat::CriticalHit => critical_hit += worth,
                Stat::CritDamage => crit_damage += worth,
                Stat::MultiHit => multi_hit += worth,
                Stat::Perfect => perfect += worth,
                Stat::Accuracy => accuracy += worth,
                _ => x *= 1.0 + worth / 100.0,
            }
        }
        // Defense can swallow a small burn whole.
        if burn && x <= 0.0 {
            return false;
        }
        if burn && self.o.dummy {
            // A tick only does the HP that is left.
            x = x.min(self.dummy_hp - 1.0);
            if x < 1.0 {
                return false;
            }
        }
        let i = s;
        self.r.neutral[i] += x;
        self.r.hits[i] += 1;
        let mut crit = false;
        if !burn {
            critical_hit += side.critical_hit;
            let crit_base = if source.kind == Kind::Summon { g.summon_crit_base } else { g.crit_base };
            let fate = &m.rules.fates[s];
            let chance = |percent: f64| (percent / 100.0).clamp(0.0, 1.0);
            let luck = Luck {
                crit: m.crit_chance(critical_hit),
                always_crit: fate.always_crit,
                crit_damage: crit_base + crit_damage / 100.0,
                double: chance(double),
                double_damage: g.double_multiplier,
                perfect: chance(perfect),
                perfect_damage: m.perfect_damage[s],
                parry: if m.parry <= accuracy || fate.never_parried || side.facing == Facing::Back { 0.0 } else { chance(((m.parry - accuracy) / 10.0).min(g.parry_cap)) },
                parried_damage: g.parried_multiplier,
                multi_hit: match (source.direct(), fate.always_multi) {
                    (false, _) => MultiHit::Never,
                    (true, true) => MultiHit::Always,
                    (true, false) => MultiHit::Chance(chance(multi_hit + fate.multi_hit)),
                },
                each: g.multi_hit_each,
                again: g.multi_hit_again,
            };
            if self.o.luck {
                (x, crit) = luck.roll(x, &mut self.rng);
            } else {
                x = luck.average(x);
                crit = m.rules.crit_matters[s] && luck.crits(&mut self.rng);
            }
        }
        self.dummy_hp = (self.dummy_hp - x).max(1.0);
        self.r.by[i] += x;
        self.r.damage += x;
        crit
    }
    /// One hit of the source, at your levels and without buffs.
    fn base(&self, s: Src) -> Hit {
        let r = &self.m.rules;
        if r.scaling[s].is_empty() {
            return r.hits[s];
        }
        let now = self.now_with(self.side(&self.m.class.sources[s]));
        r.scaling[s].iter().filter(|x| self.holds(x, &now)).fold(r.hits[s], |hit, x| hit.times(x.x))
    }

    fn burn(&self, s: Src) -> &'a Burn {
        self.m.rules.burns[s].as_ref().unwrap_or_else(|| unreachable!("{} does not burn", self.m.class.sources[s].name))
    }

    // ---- events ----

    fn land(&mut self, s: Src, locked: Option<f64>, ramp: f64) {
        let healthy = self.health();
        let x = locked.unwrap_or_else(|| self.damage(s, self.base(s)));
        let crit = self.deal(s, x * ramp);
        let (t, m) = (self.t, self.m);
        let side = self.side(&m.class.sources[s]).facing.bit();
        for p in &m.rules.procs[s] {
            let can = p.target_hp_above.is_none_or(|x| healthy > x)
                && (!p.on_crit || crit)
                && p.sides & side != 0
                && p.target_hp_below.is_none_or(|x| healthy < x)
                && (p.during.is_empty() || p.during.iter().any(|b| self.up(*b) && self.stacks[*b] >= p.stacks));
            // The roll comes last: what cannot happen must not use up a random number.
            if !can || p.every.is_some() && t < self.next[p.id] || p.chance.is_some_and(|x| self.rng.f() >= x) {
                continue;
            }
            if let Some(x) = p.every {
                self.next[p.id] = t + x;
            }
            p.then.iter().for_each(|fx| self.now(*fx));
        }
    }
    fn handle(&mut self, ev: Ev) {
        let t = self.t;
        match ev {
            Ev::Hit(s, locked, share) => self.land(s, locked, share),
            Ev::BuffOn(b, dur, add) => self.set(b, dur, add),
            Ev::BuffOff(b) => {
                // A refresh leaves its old expiry in the queue; ignore that one.
                if self.until[b] <= t + 1e-9 && self.until[b] != NEVER {
                    self.end(b);
                    // If it gave room for more MP, that is gone, and what was in it.
                    self.gain_mp(0.0);
                }
            }
            Ev::Refill => {
                if self.dummy_hp <= 1.0 {
                    self.dummy_hp = self.m.g.dummy_hp;
                }
                self.at(t + self.m.g.dummy_refill_every, Ev::Refill);
            }
            Ev::Clock => self.start_clock(),
            Ev::BurnStart(s, locked, share) => {
                let burn = self.burn(s);
                let tick = locked.unwrap_or_else(|| self.damage(s, burn.tick)) * share;
                self.burns[s] += 1;
                for i in 1..=burn.ticks {
                    self.at(t + i as f64 * burn.every, Ev::Burn(s, self.burns[s], tick));
                }
            }
            Ev::Burn(s, id, tick) => {
                if id == self.burns[s] {
                    self.deal(self.burn(s).listed, tick);
                }
            }
            Ev::Launch(s, cast, slower) => {
                let v = self.m.rules.volleys[s].as_ref().unwrap_or_else(|| unreachable!("{} is not launched", self.m.class.sources[s].name));
                let locked = self.damage(s, self.base(s));
                let (first, step) = (self.delay(v.first, slower), v.every.map_or(0.0, |d| self.delay(d, slower)));
                for i in 0..v.hits {
                    let ramp = v.growth.map_or(1.0, |(from, more)| from + more * i as f64);
                    self.at(cast + first + step * i as f64, Ev::Hit(s, Some(locked * ramp), 1.0));
                }
                // Its burn locks your buffs with the hits.
                if let Some((s, after)) = v.burn {
                    let start = self.delay(after, slower);
                    self.at(cast + start, Ev::BurnStart(s, Some(self.damage(s, self.burn(s).tick)), 1.0));
                }
            }
        }
    }
    /// Run every event up to time `to`, then stand there. Never goes past the end of the fight,
    /// which comes closer when the clock starts on the way.
    fn advance(&mut self, to: f64) {
        while self.q.peek().is_some_and(|e| e.t <= to.min(self.end)) {
            let e = self.q.pop().unwrap();
            if e.t >= self.t {
                self.t = e.t;
            }
            self.handle(e.ev);
        }
        let to = to.min(self.end);
        self.t = to;
        let dt = to - self.mp_time;
        self.mp_time = to;
        if self.m.stats.mp_regen > 0.0 {
            self.gain_mp(self.m.stats.mp_regen * dt);
        }
    }

    // ---- casting ----

    pub fn speed(&self) -> f64 {
        self.with(self.m.base_speed, &self.m.rules.speed)
    }
    fn delay(&self, d: DelayId, slower: f64) -> f64 {
        self.delays[d.at()].at(slower)
    }
    /// The step of a chain that is due, counted from 0.
    fn due(&self, chain: usize) -> usize {
        let (step, until) = self.chains[chain];
        if self.t <= until {
            step
        } else {
            0
        }
    }
    /// The step of the main chain that is due. Only classes with one have rotations that ask.
    fn main_chain(&self) -> usize {
        self.m.rules.main_chain.unwrap()
    }
    /// Whether it is due in its chain, and open if another skill has to open it.
    fn its_turn(&self, s: Skill, g: &Gate) -> bool {
        g.chain.is_none_or(|(chain, i)| self.due(chain.into()) == usize::from(i)) && (!g.opened || self.t <= self.opened[s])
    }
    /// Why waiting alone will never make it usable, if so.
    fn hopeless(&self, s: Skill) -> Option<&'static str> {
        let m = self.m;
        if !m.equipped[s] {
            Some("this build does not have it")
        } else if m.skills[s].mp > self.max_mp() {
            Some("it costs more than your max MP")
        } else if !self.its_turn(s, &m.rules.gates[s]) {
            Some("the skill it follows was not cast in the 3 s before")
        } else {
            None
        }
    }
    /// Off cooldown, affordable and allowed, ignoring the pause after the last cast.
    fn usable(&self, s: Skill) -> bool {
        let g = &self.m.rules.gates[s];
        self.ready[g.button] <= self.t + 1e-9 && self.mp >= g.mp && g.yours && g.during.is_none_or(|b| self.up(b) && self.stacks[b] >= g.stacks) && self.its_turn(s, g) && self.opens[s] <= self.t + 1e-9
    }
    fn free_at(&self, s: Skill) -> f64 {
        match self.last {
            None => 0.0,
            // Combat speed does not shorten the pause after some.
            Some((a, t, _, j)) if self.m.rules.gates[a].fixed_gap => t + self.m.gap[a][s] * j,
            Some((a, t, speed, j)) => t + self.m.gap[a][s] * self.m.reference_speed / speed * j,
        }
    }
    /// Press the button at the current time. For a skill that charges this is the release.
    fn cast(&mut self, s: Skill) {
        let (m, t) = (self.m, self.t);
        // The speed of this moment counts for everything the cast does, however late.
        let slower = m.reference_speed / self.speed();
        let jitter = 1.0 + m.jitter * (self.gap_rng.f() + self.gap_rng.f() - 1.0) * 6f64.sqrt();
        self.last = Some((s, t, self.speed(), jitter));
        self.r.casts[s] += 1;
        self.gain_mp(-m.skills[s].mp);
        if m.cooldown[s] > 0.0 {
            let k = m.rules.gates[s].button;
            // Its length is fixed at the cast. Buffs that shorten it add to your cooldown reduction (LOG, Power of the Storm).
            let cooldown = if m.rules.cooldown.is_empty() || m.class.skills[s].fixed_cooldown {
                m.cooldown[s]
            } else {
                real_cooldown(m.skills[s].cooldown, self.with(m.stats.cooldown_reduction, &m.rules.cooldown))
            };
            // With several uses the next one is there at once, unless they are used up.
            self.ready[k] = if m.rules.gates[k].uses == 1 { t } else { self.ready[k].max(t - self.stored(k)) } + cooldown;
        }
        // Casting a step makes the next one due; casting what was opened closes it.
        if let Some((chain, i)) = m.rules.gates[s].chain {
            let (chain, next) = (usize::from(chain), usize::from(i) + 1);
            self.chains[chain] = if next < m.rules.chains[chain].len() { (next, t + m.class.chains[chain].window) } else { (0, NEVER) };
        }
        self.casts_left[s] = self.casts_left[s].saturating_sub(1);
        if self.casts_left[s] == 0 {
            self.opened[s] = NEVER;
        }
        // Conditions are about the buffs before the cast does anything.
        let steps = &m.rules.steps[s];
        let holds = |x: &Step| {
            let If { up, stacks, down } = x.when;
            let enough = |b: Buff| stacks.is_none_or(|(least, most)| (least..=most).contains(&self.stacks[b]));
            up.is_none_or(|(b, left)| self.until[b] - t >= left && enough(b)) && down.is_none_or(|(b, left)| self.until[b] - t < left)
        };
        let now = steps.iter().enumerate().fold(0u64, |now, (i, x)| now | u64::from(holds(x)) << i);
        let mut used = None;
        for (_, x) in steps.iter().enumerate().filter(|(i, _)| now >> i & 1 == 1) {
            let after = x.after.map_or(t, |d| t + self.delay(d, slower));
            match x.fx {
                Fx::Land(s, share) => self.at(after, Ev::Hit(s, None, share)),
                Fx::Launch(s) => self.at(t + m.g.snapshot_delay, Ev::Launch(s, t, slower)),
                Fx::Burn(s, share) => self.at(after, Ev::BurnStart(s, None, share)),
                Fx::Give(b, lasts, add) => self.at(after, Ev::BuffOn(b, lasts, add)),
                Fx::GiveUntil(b, end) => {
                    let first = x.after.map_or(0.0, |d| self.delay(d, slower));
                    self.at(after, Ev::BuffOn(b, self.delay(end, slower) - first, 1));
                }
                Fx::End(b) => {
                    self.end(b);
                    used = Some(b);
                }
                Fx::Open(k, ..) => {
                    self.now(x.fx);
                    self.opens[k] = after;
                }
                other => self.now(other),
            }
        }
        if self.o.record {
            self.r.log.push((t, s, used));
        }
    }
    /// An effect that does not wait.
    fn now(&mut self, fx: Fx) {
        let t = self.t;
        match fx {
            Fx::Land(s, share) => self.land(s, None, share),
            Fx::Give(b, lasts, add) => self.set(b, lasts, add),
            Fx::Spend(b, n) => match self.stacks(b).saturating_sub(n) {
                0 => self.end(b),
                left => self.stacks[b] = left,
            },
            Fx::End(b) => self.end(b),
            Fx::Sooner(k, by) => self.ready[k] -= by,
            Fx::SoonerAll(by) => {
                for k in self.m.class.skills.ids().filter(|k| !self.m.class.skills[*k].fixed_cooldown) {
                    self.ready[k] -= by;
                }
            }
            // All of its uses.
            Fx::Reset(k) => self.ready[k] = self.ready[k].min(t - self.stored(k)),
            Fx::Open(k, lasts, uses) => {
                self.opened[k] = t + lasts;
                self.opens[k] = t;
                self.casts_left[k] = uses;
            }
            Fx::Gain(mp) => self.gain_mp(mp),
            Fx::Launch(_) | Fx::Burn(..) | Fx::GiveUntil(..) => unreachable!("only a cast does this"),
        }
    }
    /// Press a skill now. One that charges does that first, with events running meanwhile.
    fn press(&mut self, s: Skill, rot: &Rotation) {
        let k = &self.m.skills[s];
        if k.charge > 0.0 || k.charge_latency > 0.0 {
            let release = self.t + k.charge * 100.0 / self.speed() + k.charge_latency;
            // Whoever holds a charge sees what lights up meanwhile.
            while !self.hands.is_empty() && self.t + STEP < release.min(self.end) {
                self.advance(self.t + STEP);
                self.watch(rot);
            }
            self.advance(release);
        }
        if self.t < self.end {
            // The next press of the same skill takes its own time.
            for x in self.hands.iter_mut().filter(|x| x.is_some_and(|x| x.0 == s)) {
                *x = None;
            }
            self.cast(s);
        }
    }
    fn var(&self, v: Var) -> f64 {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        let left = |x: f64| (x - self.t).max(0.0);
        match v {
            Var::Time => self.time(),
            Var::Remaining => (self.o.length - self.time()).max(0.0),
            Var::Mp => self.mp,
            Var::MpPct => self.mp_pct(),
            Var::TargetHp => self.target_hp(),
            Var::Chain => self.due(self.main_chain()) as f64 + 1.0,
            Var::ChainRemains => left(self.chains[self.main_chain()].1),
            Var::Up(x) => b(self.up(x)),
            Var::Remains(x) => left(self.until[x]),
            Var::Ready(s) => b(self.usable(s)),
            Var::Cooldown(s) => left(self.ready[self.m.rules.gates[s].button]),
            Var::Casts(s) => self.r.casts[s] as f64,
            Var::Stacks(x) => f64::from(self.stacks(x)),
            Var::Uses(s) => {
                let k = self.m.rules.gates[s].button;
                match self.m.cooldown[k] {
                    // Those an opened skill has left.
                    _ if self.m.rules.gates[s].opened => if self.t <= self.opened[s] { f64::from(self.casts_left[s]) } else { 0.0 },
                    0.0 => 1.0,
                    cooldown => ((self.t + 1e-9 - self.ready[k]) / cooldown + 1.0).floor().clamp(0.0, self.m.rules.gates[k].uses.into()),
                }
            }
            Var::Last(s) => b(self.last.is_some_and(|l| l.0 == s)),
        }
    }

    pub fn run(mut self, rot: &Rotation) -> Outcome {
        if self.o.late > 0.0 && rot.by_hand() {
            self.hands = vec![None; rot.list.len()];
        }
        let mut opener = rot.opener.iter().copied().peekable();
        let mut stuck = 0.0;
        while self.t < self.end {
            while let Some((s, why)) = opener.peek().and_then(|&s| Some((s, self.hopeless(self.next_step(s))?))) {
                self.r.warnings.push(format!("opener skipped {}: {why}", self.m.class.skills[s].name));
                opener.next();
                stuck = 0.0;
            }
            self.watch(rot);
            // The opener is a fixed order; the priority list is looked at afresh every step.
            let in_opener = opener.peek().is_some();
            let pick = match opener.peek() {
                Some(&s) => Some(self.next_step(s)).filter(|&s| self.usable(s)),
                None => self.choose(rot),
            };
            match pick {
                // A ready skill higher up is waited for, not skipped for a quicker one below.
                Some(s) if self.free_at(s) > self.t + 1e-9 => {
                    let next = (self.t + STEP).min(self.free_at(s));
                    self.advance(next);
                }
                Some(s) => {
                    if in_opener {
                        opener.next();
                    }
                    stuck = 0.0;
                    self.press(s, rot);
                }
                None => {
                    self.r.idle += STEP;
                    if in_opener {
                        stuck += STEP;
                        if stuck > 10.0 {
                            let s = opener.next().unwrap();
                            self.r.warnings.push(format!("opener skipped {}, not usable for 10 s", self.m.class.skills[s].name));
                            stuck = 0.0;
                        }
                    }
                    self.advance(self.t + STEP);
                }
            }
        }
        self.finish()
    }
    /// A chain is written as its first skill; this gives the step that is due.
    fn next_step(&self, s: Skill) -> Skill {
        match self.m.rules.gates[s].chain {
            Some((chain, 0)) => self.m.rules.chains[usize::from(chain)][self.due(chain.into())],
            _ => s,
        }
    }
    /// What a line does now, None to wait. Nothing at all if its skill cannot be cast or its condition is not true.
    fn wants(&self, l: &Line) -> Option<Option<Skill>> {
        let s = match l.action {
            Action::Cast(s) => Some(self.next_step(s)),
            Action::Chain => {
                let chain = self.main_chain();
                Some(self.m.rules.chains[chain][self.due(chain)])
            }
            Action::Wait => None,
        };
        let can = s.is_none_or(|s| self.usable(s)) && l.cond.as_ref().is_none_or(|c| c.eval(&|v| self.var(v)) != 0.0);
        can.then_some(s)
    }
    fn choose(&self, rot: &Rotation) -> Option<Skill> {
        for (i, l) in rot.list.iter().enumerate() {
            let Some(s) = self.wants(l) else { continue };
            // Not pressed yet; whatever is below goes on meanwhile.
            if l.by_hand && !self.hands.is_empty() && self.hands[i].is_none_or(|(_, press)| press > self.t + 1e-9) {
                continue;
            }
            return s;
        }
        None
    }
    /// Notices which lines a person could press now, and decides how long each press takes. One that can no longer be
    /// cast is forgotten, and takes its time again when it comes back.
    fn watch(&mut self, rot: &Rotation) {
        if self.hands.is_empty() {
            return;
        }
        let mut waiting = false;
        for (i, l) in rot.list.iter().enumerate() {
            let wanted = if waiting || !l.by_hand && l.action != Action::Wait { None } else { self.wants(l) };
            // Nobody gets ready to press what a `wait` above still forbids.
            waiting |= wanted == Some(None);
            self.hands[i] = match (wanted.flatten(), self.hands[i]) {
                (Some(s), Some(x)) if x.0 == s => Some(x),
                // From half to one and a half times the average, mostly near it.
                (Some(s), _) => Some((s, self.t + self.o.late * (0.5 + 0.5 * (self.hand_rng.f() + self.hand_rng.f())))),
                (None, _) => None,
            };
        }
    }
    /// Play back casts at known times, whatever the simulator thinks of them.
    pub fn replay(mut self, casts: &[(f64, Skill)]) -> Outcome {
        for (i, &(t, s)) in casts.iter().enumerate() {
            self.advance(t.max(self.t));
            if t >= self.end {
                self.r.warnings.push(format!("{} casts after the end were ignored", casts.len() - i));
                break;
            }
            let absent = format!("this build does not have {}", self.m.class.skills[s].label);
            if !self.m.equipped[s] && !self.r.warnings.contains(&absent) {
                self.r.warnings.push(absent);
            }
            let late = self.ready[self.m.rules.gates[s].button] - self.t;
            if late > 0.1 {
                self.r.warnings.push(format!("{:.2} s: {} cast {late:.2} s before the simulator had it ready", self.t, self.m.class.skills[s].label));
            }
            self.cast(s);
        }
        self.finish()
    }
    fn finish(mut self) -> Outcome {
        self.advance(self.end);
        for i in self.since.ids() {
            if self.since[i] != NEVER {
                self.r.uptime[i] += self.t.min(self.until[i]) - self.since[i];
            }
        }
        self.settle();
        self.r.lift = self.lift_sum / self.o.length;
        self.r
    }
}
