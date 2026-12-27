//! Characters and game numbers: reading them, checking them, and putting them together into a model.
use crate::class::{Class, Element, Skill, Src, Table};
pub use crate::damage::Hit;
use crate::library::{Library, DEFAULT};
use crate::party::Gains;
use crate::rules::{Burn, Damage, Facing, Fate, Fx, Gate, Gets, Hits, If, Need, Numbers, Proc, Rules, Stat, Step, Volley};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Stats {
    pub critical_hit: f64,
    pub crit_damage_boost: f64,
    pub double: f64,
    pub perfect: f64,
    pub multi_hit: f64,
    pub cooldown_reduction: f64,
    pub combat_speed: f64,
    /// Attack on the stat screen, with nothing up.
    pub attack: f64,
    /// Every Attack line on your gear added up, manastones included.
    pub gear_attack: f64,
    /// The lowest and highest Attack a hit can roll, as the game lists them: weapon and Genus Insight. `attack` has their middle.
    pub min_attack: Option<f64>,
    pub max_attack: Option<f64>,
    /// Sum of your Attack increase, in %: Destruction, Might and gear.
    pub attack_increase: f64,
    pub pve_attack: f64,
    pub front_attack: f64,
    pub weapon_damage_boost: f64,
    pub power_shard_damage_boost: f64,
    pub damage_boost: f64,
    pub pve_damage_boost: f64,
    pub max_mp: f64,
    /// Combat Natural MP Regen. Taken as per second, which is not confirmed.
    pub mp_regen: f64,
    pub mp_cost_reduction: f64,
    /// These two count only against a boss.
    #[serde(default)]
    pub boss_attack: f64,
    #[serde(default)]
    pub boss_damage_boost: f64,
    /// Counts against a target whose raw defense is known. Not the same as 0 if left out: then the player is told.
    pub penetration: Option<f64>,
    /// Accuracy and PvE Accuracy together. Without it nothing is parried.
    pub accuracy: Option<f64>,
    // From one side only. Front Attack is above, because files had it first.
    #[serde(default)]
    pub back_attack: f64,
    #[serde(default)]
    pub front_damage_boost: f64,
    #[serde(default)]
    pub back_damage_boost: f64,
    #[serde(default)]
    pub front_critical_hit: f64,
    #[serde(default)]
    pub back_critical_hit: f64,
    /// Element Boosts, in %.
    #[serde(default)]
    pub fire_boost: f64,
    #[serde(default)]
    pub water_boost: f64,
    #[serde(default)]
    pub earth_boost: f64,
    #[serde(default)]
    pub wind_boost: f64,
    /// Against one kind of enemy, by its name. Counts if the target is of that species.
    #[serde(default)]
    pub species: BTreeMap<String, Species>,
}
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Species {
    pub attack: f64,
    pub damage_boost: f64,
}
impl Stats {
    /// Your own Element Boost for this kind of damage.
    fn element_boost(&self, e: Element) -> f64 {
        match e {
            Element::Physical => 0.0,
            Element::Fire => self.fire_boost,
            Element::Water => self.water_boost,
            Element::Earth => self.earth_boost,
            Element::Wind => self.wind_boost,
        }
    }
}
/// What hitting from one side adds.
#[derive(Clone, Copy, Default)]
pub struct Side {
    pub attack: f64,
    pub damage_boost: f64,
    pub critical_hit: f64,
    pub facing: Facing,
}
/// yes, no or its percentage.
#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
pub enum Shard {
    On(bool),
    Percent(f64),
}
impl Default for Shard {
    fn default() -> Self {
        Shard::On(false)
    }
}
#[derive(Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct Consumables {
    /// Points of combat speed.
    #[serde(default)]
    pub combat_speed_scroll: f64,
    #[serde(default)]
    pub battle_enhance_scroll: bool,
    #[serde(default)]
    pub benediction_scroll: bool,
    #[serde(default)]
    pub power_shard: Shard,
    #[serde(default)]
    pub roasted_fogus: bool,
    #[serde(default)]
    pub holiday_blessing: bool,
    /// +100 Accuracy, +100 Critical Hit. Only one food at a time.
    #[serde(default)]
    pub accuracy_food: bool,
    #[serde(default)]
    pub crit_food: bool,
}
/// What you hit. The training dummy if nothing is said.
#[derive(Deserialize, Clone, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Target {
    pub label: Option<String>,
    /// Something the player should know about these numbers.
    pub note: Option<String>,
    pub boss: bool,
    pub species: Option<String>,
    /// Defense as the game has it. Your Penetration comes off, and a tenth of the rest is `defense`.
    pub raw_defense: Option<f64>,
    /// Points of %, taken off your chance.
    pub double_resist: f64,
    pub multi_hit_resist: f64,
    pub perfect_resist: f64,
    /// As on a stat screen: 100 points take 10% off your chance.
    pub crit_resist: f64,
    /// The Accuracy, your PvE Accuracy included, from which on it parries nothing. Every 100 less are 10% parried, never from behind.
    pub parry: f64,
    /// Damage points taken off every cast before all multipliers, split over the hits of a cast that counts as one.
    pub defense: f64,
    /// Points of %, taken off your damage boosts.
    pub damage_tolerance: f64,
    /// Points of %, taken off your crit damage.
    pub crit_damage_tolerance: f64,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub name: String,
    #[serde(default = "default_class")]
    pub class: String,
    pub stats: Stats,
    #[serde(default)]
    pub consumables: Consumables,
    #[serde(default)]
    pub target: Target,
    /// Of every skill and passive, as the game shows it. 0 = not learned.
    pub levels: BTreeMap<String, i64>,
    pub stigmas: BTreeMap<String, i64>,
    /// Toggles such as Undefeated Mantra: the level they had when you read your stats, 0 if off. The same as now if not given.
    #[serde(default)]
    pub on_screen: BTreeMap<String, i64>,
    #[serde(default)]
    pub specs: BTreeMap<String, Vec<u8>>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Global {
    pub crit_cap: f64,
    pub crit_base: f64,
    pub summon_crit_base: f64,
    pub double_multiplier: f64,
    /// For whoever does not give Min and Max Attack.
    pub perfect_multiplier: f64,
    /// On the damage of your highest roll.
    #[serde(default = "perfect_on_top")]
    pub perfect_on_top: f64,
    pub multi_hit_hidden: f64,
    pub multi_hit_each: f64,
    pub multi_hit_again: f64,
    /// What is left of a hit that is parried, and the highest chance of it in %.
    #[serde(default = "parried")]
    pub parried_multiplier: f64,
    #[serde(default = "parry_cap")]
    pub parry_cap: f64,
    /// Accuracy or Critical Hit from food.
    #[serde(default = "food")]
    pub food: f64,
    pub snapshot_delay: f64,
    pub dummy_hp: f64,
    pub dummy_refill_every: f64,
    pub battle_enhance_boost: f64,
    pub benediction_mp: f64,
    pub power_shard: f64,
    pub target_defense_attack: f64,
    /// The dummy's Defense, against your Penetration. It takes target_defense_attack as well.
    #[serde(default)]
    pub dummy_defense: f64,
    /// One hit of somebody else in your party: % of Attack, and a fixed number.
    #[serde(default = "member_ratio")]
    pub member_ratio: f64,
    #[serde(default = "member_flat")]
    pub member_flat: f64,
    /// How much of their damage waits for cooldowns, from 0 to 1.
    #[serde(default = "half")]
    pub member_on_cooldown: f64,
    pub roasted_fogus_attack: f64,
    pub holiday_blessing_attack: f64,
}
fn member_ratio() -> f64 {
    250.0
}
fn member_flat() -> f64 {
    2900.0
}
fn jitter() -> f64 {
    0.05
}
fn half() -> f64 {
    0.5
}
fn parried() -> f64 {
    0.44
}
fn parry_cap() -> f64 {
    80.0
}
fn food() -> f64 {
    100.0
}
fn default_class() -> String {
    DEFAULT.into()
}
fn perfect_on_top() -> f64 {
    1.05
}
fn one() -> f64 {
    1.0
}
/// A tooltip at this level. Nothing at level 0.
fn tooltip(ratio: f64, levels: &[f64], hits: f64, level: usize) -> Hit {
    level.checked_sub(1).and_then(|i| levels.get(i)).map_or(Hit::default(), |x| Hit { ratio: ratio / 100.0, flat: x / hits, guard: 0.0 })
}
/// Fields that end in a number are added from that level of a stigma on. Those marked `skip` are filled in for the character's levels.
#[derive(Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct SkillData {
    #[serde(default)]
    ratio: f64,
    #[serde(default)]
    levels: Vec<f64>,
    /// Into how many hits the tooltip's damage is split.
    #[serde(default = "one")]
    hits: f64,
    /// How many times the tooltip's lowest damage one hit does, for skills that charge.
    #[serde(default = "one")]
    pub times: f64,
    #[serde(default)]
    pub cooldown: f64,
    #[serde(default)]
    cooldown_per_level: f64,
    #[serde(default)]
    cooldown_10: f64,
    #[serde(default)]
    cooldown_20: f64,
    #[serde(default)]
    pub mp: f64,
    #[serde(default)]
    mp_5: f64,
    #[serde(default)]
    duration: Vec<f64>,
    /// PvE damage multiplier from patch notes, on top of the tooltip.
    #[serde(default = "one")]
    pve: f64,
    #[serde(default)]
    pub charge: f64,
    #[serde(default)]
    pub charge_latency: f64,
    /// One of its hits.
    #[serde(skip)]
    pub hit: Hit,
    /// How long its buff lasts.
    #[serde(skip)]
    pub lasts: f64,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    #[serde(default)]
    ratio: f64,
    #[serde(default)]
    levels: Vec<f64>,
    /// Of the damage of the skill it belongs to: this effect, and each second of its burn.
    #[serde(default)]
    share: f64,
    #[serde(default)]
    tick: f64,
    #[serde(default)]
    pub interval: f64,
    #[serde(default = "one")]
    pub chance: f64,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    duration_20: f64,
    /// Seconds between two ticks of its burn, each as strong as `tick` says.
    #[serde(default = "one")]
    tick_every: f64,
    #[serde(default = "one")]
    pve: f64,
    #[serde(default)]
    pub min_target_hp: f64,
    #[serde(default)]
    min_target_hp_per_level: f64,
    #[serde(skip)]
    pub hit: Hit,
    #[serde(skip)]
    pub tick_hit: Hit,
    /// How much of one cast's defense a tick loses.
    #[serde(skip)]
    tick_part: f64,
}
/// Nothing at level 0, `first` at level 1, and `more` for each level after it.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct PerLevel {
    of: String,
    first: f64,
    more: f64,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct DataFile {
    #[serde(default)]
    buffs: Numbers,
    #[serde(default)]
    passives: Numbers,
    /// Numbers that grow with the level of a skill or passive.
    #[serde(default)]
    per_level: BTreeMap<String, PerLevel>,
    skills: BTreeMap<String, SkillData>,
    #[serde(default)]
    procs: BTreeMap<String, Effect>,
}
/// Seconds from the cast to something it does, at the reference speed.
#[derive(Clone, Copy)]
pub struct Delay {
    all: f64,
    /// How much of it is the cast, which combat speed shortens.
    cast: f64,
    /// How much of it is the flight, which is gone next to the target.
    flight: f64,
}
impl Delay {
    /// When casting takes `slower` times as long.
    pub fn at(&self, slower: f64) -> f64 {
        self.all + self.cast * (slower - 1.0)
    }
    /// Standing next to the target.
    pub fn close(&self) -> Delay {
        Delay { all: self.all - self.flight, ..*self }
    }
    pub fn flight(&self) -> f64 {
        self.flight
    }
    fn faster(&mut self, x: f64) {
        self.all /= x;
        self.cast /= x;
        self.flight /= x;
    }
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct TimingFile {
    reference_speed: f64,
    /// How much the pauses vary, as a share of them.
    #[serde(default = "jitter")]
    jitter: f64,
    gap: BTreeMap<String, BTreeMap<String, f64>>,
    delay: BTreeMap<String, f64>,
    #[serde(default)]
    cast_part: BTreeMap<String, f64>,
    #[serde(default)]
    flight: BTreeMap<String, f64>,
}

/// The numbers of the game, the same for every character.
#[derive(Clone)]
pub struct GameData {
    pub class: &'static Class,
    /// Worth telling whoever uses these numbers.
    pub notes: Vec<String>,
    g: Global,
    f: DataFile,
    t: TimingFile,
}

/// Everything the engine needs, with specialisations and stats already applied.
pub struct Model {
    pub class: &'static Class,
    pub name: String,
    /// Its file without folder and ending, to tell two of the same name apart.
    pub file: String,
    /// What it hits, in words.
    pub target: String,
    pub stats: Stats,
    pub g: Global,
    /// Every number of the class by its name, at your levels.
    pub numbers: Numbers,
    pub effects: BTreeMap<String, Effect>,
    /// What the class does, at your levels and with your specialisations.
    pub rules: Rules,
    /// At range. In the order of the class's list.
    pub delays: Vec<Delay>,
    pub skills: Table<Skill, SkillData>,
    pub cooldown: Table<Skill, f64>,
    pub equipped: Table<Skill, bool>,
    /// 0 = not learned.
    pub levels: Table<Skill, i64>,
    /// specs[skill] is a bit set: bit n is specialisation n.
    pub specs: Table<Skill, u8>,
    /// Seconds from one skill to the next.
    pub gap: Table<Skill, Table<Skill, f64>>,
    pub jitter: f64,
    pub reference_speed: f64,
    pub base_speed: f64,
    /// What hits from the front and from behind add. From the side there is nothing.
    pub front: Side,
    pub back: Side,
    /// Your own Element Boost for each source, in %.
    pub element: Table<Src, f64>,
    /// Critical Hit, and what the target takes off it.
    pub critical_hit: f64,
    pub crit_resist: f64,
    /// Your Accuracy, and what the target needs to parry nothing: 0 if it never does or yours is not known.
    pub accuracy: f64,
    pub parry: f64,
    /// Double, Multi-Hit and Perfect in %, less the target's resist, so they can be below 0.
    pub double: f64,
    pub multi_hit: f64,
    pub perfect: f64,
    /// What a Perfect of each source multiplies its average hit by.
    pub perfect_damage: Table<Src, f64>,
    pub boss: bool,
    /// The target's Defense as the game has it, and your Penetration. 0 if only its effect is known.
    pub raw_defense: f64,
    pub penetration: f64,
    /// What the target takes off every cast, however that is known.
    pub known_loss: f64,
    /// What your toggles put on your stat screen, at the levels you have now.
    pub toggles: Gains,
    /// Both multiply gear attack only. The shard skips triggered damage.
    pub weapon: f64,
    pub shard: f64,
    /// Attack that does not come from gear, before Attack increase.
    pub other_attack: f64,
    pub notes: Vec<String>,
}

/// Reads a file, without the invisible mark some editors put at its start.
pub fn read_text(p: &Path) -> Result<String, String> {
    let t = std::fs::read_to_string(p).map_err(|e| match e.kind() {
        std::io::ErrorKind::InvalidData => format!("{}: this is not a UTF-8 text file; save it again as UTF-8", p.display()),
        _ => format!("{}: {e}", p.display()),
    })?;
    Ok(t.strip_prefix('\u{feff}').map(String::from).unwrap_or(t))
}
/// Puts the file's name before every line of an error.
pub fn in_file(p: &Path, error: &str) -> String {
    error.lines().map(|l| format!("{}: {l}", p.display())).collect::<Vec<_>>().join("\n")
}
/// Every number in a data file must be a sane one: some of them count events, so a huge one never ends.
fn check_numbers(name: &str, v: &toml::Value) -> Result<(), String> {
    let x = match v {
        toml::Value::Table(t) => return t.iter().try_for_each(|(k, v)| check_numbers(&format!("{name}.{k}"), v)),
        toml::Value::Array(a) => return a.iter().try_for_each(|v| check_numbers(name, v)),
        toml::Value::Float(x) => *x,
        toml::Value::Integer(x) => *x as f64,
        _ => return Ok(()),
    };
    if x.abs() <= 1e6 {
        Ok(())
    } else {
        Err(format!("{name} = {x}: must be between -1000000 and 1000000"))
    }
}

/// Slots for stigmas. The 2026-12-23 patch added the sixth.
const MAX_STIGMAS: usize = 6;
/// Highest levels, bonuses included.
const MAX_LEVEL: i64 = 40;
const MAX_STIGMA_LEVEL: i64 = 25;
/// Skill level at which specialisations 1 to 5 open.
const SPEC_LEVELS: [i64; 5] = [8, 8, 8, 12, 16];
/// How many specialisations fit at a skill level.
fn slots(level: i64) -> usize {
    [8, 12, 20].iter().filter(|x| level >= **x).count()
}
impl GameData {
    /// From the contents of game.toml and the class's skills.toml and timing.toml.
    pub fn parse(class: &'static Class, game: &str, skills: &str, timing: &str) -> Result<GameData, String> {
        fn read<T: serde::de::DeserializeOwned>(file: &str, text: &str) -> Result<T, String> {
            let bad = |e: toml::de::Error| format!("{file}:\n{e}");
            let numbers: toml::Table = toml::from_str(text).map_err(bad)?;
            numbers.iter().try_for_each(|(k, v)| check_numbers(k, v)).map_err(|e| format!("{file}: {e}"))?;
            toml::from_str(text).map_err(bad)
        }
        let (g, f, t): (Global, DataFile, TimingFile) = (read("game.toml", game)?, read("skills.toml", skills)?, read("timing.toml", timing)?);
        at_least("game.toml dummy_refill_every", g.dummy_refill_every, 0.01)?;
        limit("game.toml member_on_cooldown", g.member_on_cooldown, 0.0, 1.0)?;
        check_data(class, &f, &t)?;
        Ok(GameData { class, g, f, t, notes: vec![] })
    }
}
impl Character {
    pub fn parse(text: &str) -> Result<Character, String> {
        toml::from_str(text).map_err(|e| {
            let e = e.to_string();
            // Anything else, such as a misspelled name, says more than what is missing because of it.
            Some(&e).filter(|e| e.contains("missing field")).and_then(|_| missing(text)).unwrap_or(e)
        })
    }
}
/// A character file as a model, with the numbers of its class.
/// With `target`, against that instead of the file's own.
pub fn load(p: &Path, library: &Library, target: Option<&Target>) -> Result<Model, String> {
    let text = read_text(p)?;
    let mut m = model(&text, library, target).map_err(|e| {
        // Its class matters for most mistakes, and leaving it out is one of them.
        let named = toml::from_str::<toml::Table>(&text).map_or(true, |t| t.contains_key("class"));
        in_file(p, &if named { e } else { format!("{e}\nit does not say its class, so it was read as a {DEFAULT}; add a line such as class = \"{DEFAULT}\" at the top") })
    })?;
    m.file = p.file_stem().unwrap_or_default().to_string_lossy().into();
    Ok(m)
}
/// The made-up character of a class that comes with the program.
pub fn example(class: &str, library: &Library, target: Option<&Target>) -> Result<Model, String> {
    let x = crate::classes::ALL.iter().find(|x| x.name == class).ok_or(format!("the class {class} has no example character; give one with -c"))?;
    model(x.example, library, target)
}
fn model(text: &str, library: &Library, target: Option<&Target>) -> Result<Model, String> {
    let mut c = Character::parse(text)?;
    if let Some(x) = target {
        c.target = x.clone();
    }
    Model::new(&c, &*library.data(&c.class)?)
}
/// What every character file needs. A test checks that this list is complete.
const NEEDED: [&str; 4] = ["name", "stats", "levels", "stigmas"];
const NEEDED_STATS: [&str; 19] = [
    "critical_hit", "crit_damage_boost", "double", "perfect", "multi_hit", "cooldown_reduction", "combat_speed", "attack", "gear_attack", "attack_increase",
    "pve_attack", "front_attack", "weapon_damage_boost", "power_shard_damage_boost", "damage_boost", "pve_damage_boost", "max_mp", "mp_regen", "mp_cost_reduction",
];
/// Everything that is missing at once: the parser stops at the first.
fn missing(text: &str) -> Option<String> {
    let t: toml::Table = toml::from_str(text).ok()?;
    let absent = |t: &toml::Table, all: &[&str]| all.iter().filter(|x| !t.contains_key(**x)).copied().collect::<Vec<_>>().join(", ");
    let stats = t.get("stats").and_then(|x| x.as_table()).map_or(String::new(), |x| absent(x, &NEEDED_STATS));
    let whole = absent(&t, &NEEDED);
    let mut said = vec![];
    if !whole.is_empty() {
        said.push(format!("missing: {whole}"));
    }
    if !stats.is_empty() {
        said.push(format!("missing in [stats]: {stats}"));
    }
    (!said.is_empty()).then(|| said.join("\n") + "\nthe example_... files in characters/ have everything; copy one of the same class")
}
fn check_data(c: &Class, f: &DataFile, t: &TimingFile) -> Result<(), String> {
    for sk in c.skills.iter() {
        let button = &c.skills[sk.button].name;
        f.skills.get(&sk.name).ok_or(format!("skills.toml has no [skills.{}]", sk.name))?;
        let row = t.gap.get(button).ok_or(format!("timing.toml has no [gap.{button}]"))?;
        row.get("default").ok_or(format!("timing.toml [gap.{button}] needs a default"))?;
    }
    for sk in c.skills.iter() {
        let endless = |x: &&crate::rules::StepDef| matches!(x.fx, crate::rules::FxDef::Give(_, crate::rules::Lasts::Skill, _));
        if sk.steps.iter().any(|x| endless(&x)) && f.skills[&sk.name].duration.is_empty() {
            return Err(format!("skills.toml [skills.{}] needs a duration for the buff it gives, or class.toml says how long it lasts", sk.name));
        }
    }
    let list = |name: String, v: &[f64], levels: i64| {
        if !v.is_empty() && v.len() != levels as usize {
            return Err(format!("skills.toml {name} has {} levels, not {levels}", v.len()));
        }
        v.iter().try_for_each(|x| at_least(&format!("skills.toml {name}"), *x, 0.0))
    };
    for (k, x) in &f.skills {
        let s = c.skill(k).ok_or(format!("skills.toml: unknown skill {k}"))?;
        let max = if c.skills[s].stigma { MAX_STIGMA_LEVEL } else { MAX_LEVEL };
        list(format!("[skills.{k}] levels"), &x.levels, max)?;
        list(format!("[skills.{k}] duration"), &x.duration, max)?;
        at_least(&format!("skills.toml [skills.{k}] hits"), x.hits, 1.0)?;
        let lowest = x.cooldown + x.cooldown_10 + x.cooldown_20 + x.cooldown_per_level * (max - 1) as f64;
        for (what, v) in [("ratio", x.ratio), ("times", x.times), ("cooldown", lowest), ("pve", x.pve), ("charge", x.charge), ("charge_latency", x.charge_latency)] {
            at_least(&format!("skills.toml [skills.{k}] {what}"), v, 0.0)?;
        }
    }
    for (k, x) in &f.procs {
        list(format!("[procs.{k}] levels"), &x.levels, MAX_LEVEL)?;
        for (what, v) in [("interval", x.interval), ("chance", x.chance), ("duration", x.duration), ("duration_20", x.duration_20)] {
            at_least(&format!("skills.toml [procs.{k}] {what}"), v, 0.0)?;
        }
        at_least(&format!("skills.toml [procs.{k}] tick_every"), x.tick_every, 0.05)?;
    }
    for (k, x) in &f.per_level {
        if c.skill(&x.of).is_none() && !c.passives.contains(&x.of) {
            return Err(format!("skills.toml [per_level] {k}: unknown skill or passive {}", x.of));
        }
        if f.buffs.contains_key(k) || f.passives.contains_key(k) {
            return Err(format!("skills.toml: {k} is there twice"));
        }
    }
    // Every name the rules use must be there, and every number must be used, or it was meant for something that does not happen.
    let mut have = class_numbers(f, &|_| 0);
    let derive = c.derive.as_ref();
    let given: Vec<String> = f.buffs.keys().chain(f.passives.keys()).chain(f.per_level.keys()).cloned().collect();
    if let Some(x) = derive.and_then(|d| d.reads.iter().find(|x| !have.contains_key(**x))) {
        return Err(format!("skills.toml has no {x}"));
    }
    if let Some(d) = derive {
        (d.run)(&|_| 0, &mut have);
    }
    let used = c.numbers();
    if let Some(x) = used.iter().find(|x| !have.contains_key(**x)) {
        return Err(format!("skills.toml has no {x}"));
    }
    if let Some(x) = given.iter().find(|x| !used.contains(&x.as_str()) && !derive.is_some_and(|d| d.reads.contains(&x.as_str()))) {
        return Err(format!("skills.toml: nothing uses {x}"));
    }
    for x in c.sources.iter() {
        let needs = !matches!(x.damage, Damage::Skill(..) | Damage::Listed);
        if needs && !f.procs.contains_key(&x.name) {
            return Err(format!("skills.toml has no [procs.{}]", x.name));
        }
    }
    for m in &c.mods {
        // Slower than standing still never ends.
        for (_, x) in m.stats.iter().filter(|x| x.0 == Stat::Speed) {
            let name = if let crate::rules::Num::Named(n) = x { n } else { "speed" };
            at_least(&format!("skills.toml {name}"), x.of(&have) * m.times, 0.0)?;
        }
    }
    for (k, row) in &t.gap {
        c.skill(k).ok_or(format!("timing.toml: unknown skill {k}"))?;
        for (k2, x) in row {
            if k2 != "default" && k2 != "chain" && c.skill(k2).is_none() {
                return Err(format!("timing.toml [gap.{k}]: unknown skill {k2}"));
            }
            // Casts that take no time would never end.
            at_least(&format!("timing.toml [gap.{k}] {k2}"), *x, 0.01)?;
        }
    }
    at_least("timing.toml reference_speed", t.reference_speed, 1.0)?;
    if let Some(x) = c.delays.iter().find(|x| !t.delay.contains_key(*x)) {
        return Err(format!("timing.toml [delay] has no {x}"));
    }
    if let Some(x) = t.delay.keys().find(|x| !c.delays.contains(x)) {
        return Err(format!("timing.toml [delay]: nothing uses {x}"));
    }
    for (what, part) in [("cast_part", &t.cast_part), ("flight", &t.flight)] {
        if let Some(x) = part.keys().find(|x| !t.delay.contains_key(*x)) {
            return Err(format!("timing.toml [{what}]: {x} is not in [delay]"));
        }
    }
    for (k, all) in &t.delay {
        let part = |x: &BTreeMap<String, f64>| x.get(k).copied().unwrap_or(0.0);
        at_least(&format!("timing.toml [delay] {k}"), *all, 0.0)?;
        limit(&format!("timing.toml [flight] {k}"), part(&t.flight), 0.0, *all)?;
        limit(&format!("timing.toml [cast_part] {k}"), part(&t.cast_part), 0.0, *all - part(&t.flight))?;
    }
    // The widest roll is 1 +- jitter * 2.45, which must stay above 0.
    limit("timing.toml jitter", t.jitter, 0.0, 0.4)
}
/// The class's numbers by name, before anything changes them: its files, and `effect.interval` and the like for [procs].
fn class_numbers(f: &DataFile, level: &dyn Fn(&str) -> i64) -> Numbers {
    let mut n: Numbers = f.buffs.iter().chain(&f.passives).map(|(k, x)| (k.clone(), *x)).collect();
    for (k, x) in &f.per_level {
        let l = level(&x.of);
        n.insert(k.clone(), if l > 0 { x.first + x.more * (l - 1) as f64 } else { 0.0 });
    }
    for (k, x) in &f.procs {
        // Only a passive has a level of the same name.
        let hp = if level(k) > 0 { x.min_target_hp + x.min_target_hp_per_level * (level(k) - 1) as f64 } else { 0.0 };
        for (what, v) in [("interval", x.interval), ("chance", x.chance), ("duration", x.duration), ("tick_every", x.tick_every), ("min_target_hp", hp)] {
            n.insert(format!("{k}.{what}"), v);
        }
    }
    n
}
fn limit(name: &str, x: f64, min: f64, max: f64) -> Result<(), String> {
    if (min..=max).contains(&x) {
        Ok(())
    } else {
        Err(format!("{name} = {x}: must be between {min} and {max}"))
    }
}
fn at_least(name: &str, x: f64, min: f64) -> Result<(), String> {
    limit(name, x, min, 1e6)
}
/// Every stat with its limits. NaN and infinity are outside all of them.
fn check_stats(c: &Character) -> Result<Vec<String>, String> {
    let (s, scroll, target) = (&c.stats, c.consumables.combat_speed_scroll, &c.target);
    const ANY: f64 = 1e6;
    let table = [
        ("stats.critical_hit", s.critical_hit, 0.0, ANY),
        ("stats.crit_damage_boost", s.crit_damage_boost, 0.0, ANY),
        ("stats.double", s.double, 0.0, 100.0),
        ("stats.perfect", s.perfect, 0.0, 100.0),
        ("stats.multi_hit", s.multi_hit, 0.0, 100.0),
        ("stats.cooldown_reduction", s.cooldown_reduction, 0.0, 100.0),
        ("stats.combat_speed", s.combat_speed, 0.0, 1000.0),
        ("stats.attack", s.attack, 0.0, ANY),
        ("stats.gear_attack", s.gear_attack, 0.0, ANY),
        ("stats.min_attack", s.min_attack.unwrap_or(0.0), 0.0, ANY),
        ("stats.max_attack", s.max_attack.unwrap_or(0.0), 0.0, ANY),
        ("stats.attack_increase", s.attack_increase, 0.0, ANY),
        ("stats.pve_attack", s.pve_attack, 0.0, ANY),
        ("stats.front_attack", s.front_attack, 0.0, ANY),
        ("stats.weapon_damage_boost", s.weapon_damage_boost, 0.0, ANY),
        ("stats.power_shard_damage_boost", s.power_shard_damage_boost, 0.0, ANY),
        ("stats.damage_boost", s.damage_boost, 0.0, ANY),
        ("stats.pve_damage_boost", s.pve_damage_boost, 0.0, ANY),
        ("stats.max_mp", s.max_mp, 1.0, ANY),
        ("stats.mp_regen", s.mp_regen, 0.0, ANY),
        ("stats.mp_cost_reduction", s.mp_cost_reduction, 0.0, 100.0),
        ("stats.boss_attack", s.boss_attack, 0.0, ANY),
        ("stats.boss_damage_boost", s.boss_damage_boost, 0.0, ANY),
        ("stats.penetration", s.penetration.unwrap_or(0.0), 0.0, ANY),
        ("stats.back_attack", s.back_attack, 0.0, ANY),
        ("stats.front_damage_boost", s.front_damage_boost, 0.0, ANY),
        ("stats.back_damage_boost", s.back_damage_boost, 0.0, ANY),
        ("stats.front_critical_hit", s.front_critical_hit, 0.0, ANY),
        ("stats.back_critical_hit", s.back_critical_hit, 0.0, ANY),
        ("stats.fire_boost", s.fire_boost, 0.0, ANY),
        ("stats.water_boost", s.water_boost, 0.0, ANY),
        ("stats.earth_boost", s.earth_boost, 0.0, ANY),
        ("stats.wind_boost", s.wind_boost, 0.0, ANY),
        ("target.raw_defense", target.raw_defense.unwrap_or(0.0), 0.0, ANY),
        ("target.double_resist", target.double_resist, 0.0, 100.0),
        ("target.multi_hit_resist", target.multi_hit_resist, 0.0, 100.0),
        ("target.perfect_resist", target.perfect_resist, 0.0, 100.0),
        ("target.crit_resist", target.crit_resist, 0.0, ANY),
        ("target.parry", target.parry, 0.0, ANY),
        ("stats.accuracy", s.accuracy.unwrap_or(0.0), 0.0, ANY),
        ("target.defense", target.defense, 0.0, ANY),
        ("target.damage_tolerance", target.damage_tolerance, 0.0, ANY),
        ("target.crit_damage_tolerance", target.crit_damage_tolerance, 0.0, 100.0),
        ("consumables.combat_speed_scroll", scroll, 0.0, 1000.0),
        ("stats.combat_speed + consumables.combat_speed_scroll", s.combat_speed + scroll, 0.0, 1000.0),
    ];
    let mut notes = vec![];
    for (name, x) in &s.species {
        limit(&format!("stats.species.{name}.attack"), x.attack, 0.0, ANY)?;
        limit(&format!("stats.species.{name}.damage_boost"), x.damage_boost, 0.0, ANY)?;
    }
    match (s.min_attack, s.max_attack) {
        (Some(min), Some(max)) if min > max => return Err(format!("stats: min_attack = {min} is more than max_attack = {max}")),
        (Some(_), None) | (None, Some(_)) => return Err("stats: min_attack and max_attack belong together; give both or neither".into()),
        _ => {}
    }
    if target.raw_defense.is_some() && target.defense > 0.0 {
        return Err("target: raw_defense and defense are two ways to say the same; give one".into());
    }
    if let Some(x) = &target.note {
        notes.push(format!("target {}: {x}", target.label.as_deref().unwrap_or("numbers")));
    }
    if target.boss && target.raw_defense.is_some() && s.penetration.is_none() {
        notes.push("stats.penetration is not given, so all of the target's defense counts; the stat screen shows yours".into());
    }
    if target.boss && target.parry > 0.0 && s.accuracy.is_none() {
        notes.push("stats.accuracy is not given (Accuracy and PvE Accuracy together), so nothing is parried; this target parries below ".to_string() + &target.parry.to_string());
    }
    if let Some(x) = target.species.as_ref().filter(|x| !s.species.is_empty() && !s.species.contains_key(*x)) {
        notes.push(format!("stats.species has nothing for {x}, which this target is"));
    }
    for (name, x, min, max) in table {
        limit(name, x, min, max)?;
        if max == 100.0 && x > 0.0 && x < 1.0 {
            notes.push(format!("{name} = {x} means {x}%, did you mean {}?", (x * 1e5).round() / 1e3));
        }
    }
    if s.critical_hit > 0.0 && s.critical_hit < 100.0 {
        notes.push(format!("stats.critical_hit = {} means {}%; the stat screen shows a number such as 1785", s.critical_hit, s.critical_hit / 10.0));
    }
    let resists = target.double_resist + target.multi_hit_resist + target.perfect_resist + target.crit_resist + target.parry + target.damage_tolerance + target.crit_damage_tolerance;
    if target.boss {
        if target.defense == 0.0 && target.raw_defense.is_none() {
            notes.push("target: this boss has no defense set, so the dummy's is used; data/targets.toml has measured ones".into());
        }
    } else if resists + target.defense + target.raw_defense.unwrap_or(0.0) > 0.0 {
        notes.push("target: defense, tolerances and resists count only with boss = true".into());
    }
    Ok(notes)
}
/// The levels of a character file, by name. Every skill and passive must be there, so nothing is guessed.
fn check_levels(class: &Class, c: &Character) -> Result<(), String> {
    let name_of = |s: Skill| class.skills[s].name.as_str();
    let known: Vec<&str> = class.own_level().map(name_of).chain(class.passives.iter().map(String::as_str)).collect();
    for (name, level) in &c.levels {
        if let Some(leader) = class.skill(name).map(|s| (s, class.skills[s].leader)).filter(|(s, l)| s != l).map(|x| x.1) {
            return Err(format!("levels: {name} has the level of {}; leave it out", name_of(leader)));
        }
        if !known.contains(&name.as_str()) {
            let hint = if class.skill(name).is_some() { "it is a stigma; list it under [stigmas]".into() } else { format!("use {}", known.join(", ")) };
            return Err(format!("levels: unknown skill {name}; {hint}"));
        }
        if !(0..=MAX_LEVEL).contains(level) {
            return Err(format!("levels.{name} = {level}: must be between 0 (not learned) and {MAX_LEVEL}"));
        }
    }
    let missing: Vec<&str> = known.into_iter().filter(|x| !c.levels.contains_key(*x)).collect();
    if !missing.is_empty() {
        return Err(format!("levels: {} missing; give the level the game shows, or 0 if you have not learned it", missing.join(", ")));
    }
    for (name, level) in &c.stigmas {
        if name == "other" {
            limit("stigmas.other (how many more you have)", *level as f64, 0.0, MAX_STIGMAS as f64)?;
        } else if !class.skill(name).is_some_and(|x| class.skills[x].stigma) {
            let all: Vec<&str> = class.stigmas().map(name_of).collect();
            return Err(format!("unknown stigma {name}; use up to {MAX_STIGMAS} of {}, or other = how many more", all.join(", ")));
        } else if !(1..=MAX_STIGMA_LEVEL).contains(level) {
            return Err(format!("stigmas.{name} = {level}: must be between 1 and {MAX_STIGMA_LEVEL}; leave the line out if you do not have it"));
        }
    }
    for (name, level) in &c.on_screen {
        let toggle = class.skill(name).filter(|s| class.mods.iter().any(|m| m.on_screen && m.need.level.as_ref().is_some_and(|x| x.0 == class.skills[*s].name)));
        toggle.ok_or_else(|| format!("on_screen: {name} is not a toggle that the stat screen has"))?;
        limit(&format!("on_screen.{name}"), *level as f64, 0.0, MAX_STIGMA_LEVEL as f64)?;
    }
    let count: i64 = c.stigmas.iter().map(|(name, level)| if name == "other" { *level } else { 1 }).sum();
    if count > MAX_STIGMAS as i64 {
        return Err(format!("{count} stigmas, at most {MAX_STIGMAS} fit"));
    }
    Ok(())
}

/// What a member of your party can get.
const PARTY: [Stat; 13] = [
    Stat::Attack, Stat::Boost, Stat::Double, Stat::CriticalHit, Stat::Taken, Stat::CritDamage, Stat::MultiHit, Stat::Weapon, Stat::Perfect, Stat::Accuracy, Stat::Defense, Stat::Cooldown, Stat::Speed,
];
/// Cooldown after reduction, rounded down to the game's 0.05 s step.
pub fn real_cooldown(base: f64, reduction_pct: f64) -> f64 {
    (base * (1.0 - reduction_pct / 100.0) / 0.05 + 1e-6).floor() * 0.05
}

impl Model {
    pub fn spec(&self, s: Skill, n: u8) -> bool {
        self.specs[s] & (1 << n) != 0
    }
    /// From 0 to 1, with this much Critical Hit.
    pub fn crit_chance(&self, critical_hit: f64) -> f64 {
        ((critical_hit - self.crit_resist) / 10.0).min(self.g.crit_cap).max(0.0) / 100.0
    }
    /// Seconds from a cast to what timing.toml calls this, when casting takes `slower` times as long.
    pub fn delay(&self, name: &str, slower: f64) -> Option<f64> {
        self.class.delays.iter().position(|x| x == name).map(|i| self.delays[i].at(slower))
    }
    pub fn new(c: &Character, data: &GameData) -> Result<Model, String> {
        let GameData { class, g, f, t, .. } = data;
        let class: &'static Class = class;
        let name_of = |s: Skill| class.skills[s].name.as_str();
        if c.class != class.name {
            return Err(format!("this is a {}, not a {}", c.class, class.name));
        }
        let mut notes = [data.notes.clone(), check_stats(c)?].concat();
        let s = &c.stats;
        check_levels(class, c)?;
        let level = |s: Skill| c.stigmas.get(name_of(s)).or(c.levels.get(name_of(class.skills[s].leader))).copied().unwrap_or(0);
        let level_of = |name: &str| class.skill(name).map_or_else(|| c.levels.get(name).copied().unwrap_or(0), level);
        let mut skills = class.skills.map(|x| f.skills[name_of(x)].clone());
        let mut equipped = class.skills.map(|x| level(x) > 0);
        // Specialisations
        let mut specs = class.skills.map(|_| 0u8);
        for (name, list) in &c.specs {
            let all = || class.own_level().map(name_of).collect::<Vec<_>>().join(", ");
            let sk = class.skill(name).ok_or_else(|| format!("specs: unknown skill {name}; use one of {}", all()))?;
            if class.skills[sk].stigma {
                return Err(format!("specs: {name} is a stigma and has no specialisations"));
            }
            let leader = class.skills[sk].leader;
            if leader != sk {
                return Err(format!("specs: {name} shares {}'s; set them there", name_of(leader)));
            }
            let fit = slots(level(sk));
            if list.len() > fit {
                return Err(format!("specs: {name} has {} specialisations, at most {fit} fit at level {}", list.len(), level(sk)));
            }
            for &x in list {
                if !(1..=5).contains(&x) {
                    return Err(format!("specs: {name} {x}: numbers go from 1 to 5"));
                }
                if specs[sk] & (1 << x) != 0 {
                    return Err(format!("specs: {name} lists {x} twice"));
                }
                // Things that change damage but have no measured size: refuse rather than mislead.
                let unbuilt = class.skills[sk].unlocks.iter().filter(|u| u.line.spec == Some(x)).find_map(|u| u.line.not_built.as_ref());
                if let Some(what) = unbuilt {
                    return Err(format!("specs: {name} {x} ({what}) is not built yet"));
                }
                let needs = SPEC_LEVELS[x as usize - 1];
                if level(sk) < needs {
                    return Err(format!("specs: {name} {x} opens at level {needs}; yours is {}", level(sk)));
                }
                specs[sk] |= 1 << x;
            }
        }
        let has = |s: Skill, n: u8| specs[s] & (1 << n) != 0;
        let ok = |n: &Need| {
            n.spec.is_none_or(|(s, x)| has(s, x)) && !n.without.is_some_and(|(s, x)| has(s, x)) && n.level.as_ref().is_none_or(|(name, least)| level_of(name) >= *least)
        };
        for s in class.skills.ids() {
            if let Some((other, spec)) = class.skills[s].needs {
                equipped[s] = has(other, spec);
            }
        }
        // What specialisations and levels change.
        let unlocks: Vec<_> = class.skills.iter().flat_map(|x| &x.unlocks).filter(|u| u.line.spec.is_none_or(|n| has(u.skill, n)) && u.line.level.is_none_or(|l| level(u.skill) >= l)).collect();
        for u in &unlocks {
            let (name, n) = (name_of(u.skill), u.line.spec.unwrap_or(0));
            if let Some(what) = &u.line.unchecked {
                notes.push(format!("{name} {n} ({what}) follows its tooltip text; never measured in game"));
            }
        }
        for u in unlocks.iter().filter(|u| u.line.no_damage.is_some() && u.line.note) {
            notes.push(format!("{} {} has no effect on damage in this simulator", name_of(u.skill), u.line.spec.unwrap_or(0)));
        }
        let mut numbers = class_numbers(f, &level_of);
        if let Some(d) = &class.derive {
            (d.run)(&level_of, &mut numbers);
        }
        unlocks.iter().for_each(|u| u.add_to(&mut numbers));
        // `x` is worth something from this level of the stigma on.
        let from = |s: Skill, least: i64, x: f64| if level(s) >= least { x } else { 0.0 };
        let whole = |s: Skill| {
            let k = &f.skills[name_of(s)];
            tooltip(k.ratio, &k.levels, k.hits, level(s) as usize)
        };
        for (sk, k) in class.skills.ids().zip(skills.iter_mut()) {
            k.hit = whole(class.skills[sk].button).times(k.times * k.pve / k.hits);
            k.cooldown += k.cooldown_per_level * (level(sk) - 1).max(0) as f64 + from(sk, 10, k.cooldown_10) + from(sk, 20, k.cooldown_20);
            k.mp += from(sk, 5, k.mp_5);
            k.lasts = (level(sk) as usize).checked_sub(1).and_then(|i| k.duration.get(i)).copied().unwrap_or(0.0);
        }
        for u in &unlocks {
            for s in &u.skills {
                let k = &mut skills[*s];
                u.change(&mut k.mp, &mut k.cooldown, &mut k.charge, &mut k.hit, &numbers);
            }
        }
        // Damage of what is not a skill: a passive, or a part of a skill.
        let mut effects = f.procs.clone();
        for x in class.sources.iter() {
            let (all, owner) = match &x.damage {
                Damage::Passive(name) => (None, level_of(name)),
                Damage::ShareOf(s, hits) => (Some(whole(*s).times(hits * f.skills[name_of(*s)].times)), level(*s)),
                _ => continue,
            };
            let e = effects.get_mut(&x.name).unwrap();
            match all {
                Some(all) => {
                    e.hit = all.times(e.share * e.pve);
                    e.tick_hit = all.times(e.tick * e.pve);
                    if let Damage::ShareOf(_, hits) = &x.damage {
                        e.tick_part = e.tick * hits;
                    }
                    // Specialisations have added to these already.
                    let lasts = numbers.get_mut(&format!("{}.duration", x.name)).unwrap();
                    *lasts += if owner >= 20 { e.duration_20 } else { 0.0 };
                    e.duration = *lasts;
                    e.tick_every = numbers[&format!("{}.tick_every", x.name)];
                }
                None => e.hit = tooltip(e.ratio, &e.levels, 1.0, owner as usize).times(e.pve),
            }
        }
        let mut resist = if c.target.boss { c.target.clone() } else { Target::default() };
        let known_defense = resist.raw_defense.is_some() || resist.defense > 0.0;
        // Whoever does not give their Penetration is taken to have enough for the dummy.
        if !known_defense && s.penetration.is_some() {
            resist.raw_defense = Some(g.dummy_defense);
        }
        if let Some(raw) = resist.raw_defense {
            resist.defense = (raw - s.penetration.unwrap_or(0.0)).max(0.0) / 10.0;
        }
        // How much of a cast's loss each hit carries.
        for k in skills.iter_mut() {
            k.hit.guard = k.pve / k.hits;
        }
        for x in effects.values_mut() {
            (x.hit.guard, x.tick_hit.guard) = (x.pve, x.pve * x.tick_part);
        }
        // MEASURED on Ludra: a fireball of Firestorm loses a fifth of the defense, each extra hit of a wall all of it.
        // A tick loses the part of it that it is of the whole hit: ticks shrink as much as hits. MEASURED on Ludra with a Sorcerer's
        // walls (2,079 ticks) and on three bosses with a Cleric's burns (580 ticks).
        if resist.defense > 0.0 {
            for k in skills.iter_mut() {
                k.hit.flat -= resist.defense * k.pve / k.hits;
            }
            for x in effects.values_mut() {
                x.hit.flat -= resist.defense * x.pve;
                x.tick_hit.flat -= resist.defense * x.pve * x.tick_part;
            }
        }
        for k in skills.iter_mut().filter(|k| k.mp > 0.0) {
            k.mp *= 1.0 - s.mp_cost_reduction / 100.0;
        }
        let cooldown = class.skills.map(|x| real_cooldown(skills[x].cooldown, s.cooldown_reduction));
        // Pauses and delays, with the skill speed that specialisations give.
        let mut gap = class.skills.map(|_| class.skills.map(|_| 0.0));
        for (k, row) in &t.gap {
            let a = class.skill(k).unwrap();
            for b in class.skills.ids() {
                // The main chain has a pause of its own after any skill, the steps of other chains only after each other.
                let own_chain = class.chains.iter().any(|x| x.steps.contains(&b) && (x.main || x.steps.contains(&a)));
                let key = if own_chain { "chain" } else { name_of(class.skills[b].button) };
                gap[a][b] = *row.get(name_of(b)).or(row.get(key)).unwrap_or(&row["default"]);
            }
        }
        for a in class.skills.ids() {
            gap[a] = gap[class.skills[a].button].clone();
        }
        let part = |x: &BTreeMap<String, f64>, name: &String| x.get(name).copied().unwrap_or(0.0);
        let mut delays: Vec<Delay> = class.delays.iter().map(|x| Delay { all: t.delay[x], cast: part(&t.cast_part, x), flight: part(&t.flight, x) }).collect();
        for u in &unlocks {
            if let Some(x) = u.faster() {
                u.skills.iter().for_each(|s| gap[*s].iter_mut().for_each(|v| *v /= x));
                u.delays.iter().for_each(|d| delays[d.at()].faster(x));
            }
            if let Some(x) = u.hits_faster() {
                u.delays.iter().for_each(|d| delays[d.at()].faster(x));
            }
        }
        let mut stats = c.stats.clone();
        // Toggles are on the stat screen, at the level they had there. Another level now makes a difference.
        let mut toggles = Gains::default();
        let then = |name: &str| c.on_screen.get(name).copied().unwrap_or_else(|| level_of(name));
        let numbers_then = class_numbers(f, &then);
        let mut accuracy = s.accuracy;
        for m in class.mods.iter().filter(|m| m.on_screen) {
            let (name, least) = m.need.level.as_ref().unwrap();
            if *least == 1 && level_of(name) == 0 && !c.on_screen.contains_key(name) {
                let label = class.skill(name).map_or(name.as_str(), |s| class.skills[s].label.as_str());
                notes.push(format!("this build has no {label}. If it was on when you read your stats, they are too high: give the level it had then as {name} under [on_screen], else 0"));
            }
        }
        for m in class.mods.iter().filter(|m| m.on_screen) {
            for (stat, x) in &m.stats {
                let (name, least) = m.need.level.as_ref().unwrap();
                let now = if level_of(name) >= *least { x.of(&numbers) } else { 0.0 };
                let before = if then(name) >= *least { x.of(&numbers_then) } else { 0.0 };
                toggles.add(*stat, now);
                if now != before {
                    *match stat {
                        Stat::Boost => &mut stats.pve_damage_boost,
                        Stat::CriticalHit => &mut stats.critical_hit,
                        Stat::CritDamage => &mut stats.crit_damage_boost,
                        Stat::Perfect => &mut stats.perfect,
                        _ => accuracy.get_or_insert(0.0),
                    } += now - before;
                }
            }
        }
        if c.target.boss {
            stats.pve_attack += stats.boss_attack;
            stats.pve_damage_boost += stats.boss_damage_boost;
        }
        if let Some(x) = c.target.species.as_ref().and_then(|x| stats.species.get(x)).copied() {
            stats.pve_attack += x.attack;
            stats.pve_damage_boost += x.damage_boost;
        }
        let mut g = g.clone();
        if known_defense {
            g.target_defense_attack = 0.0;
        }
        stats.damage_boost -= resist.damage_tolerance;
        stats.crit_damage_boost -= resist.crit_damage_tolerance;
        let use_ = &c.consumables;
        if use_.benediction_scroll {
            stats.max_mp += g.benediction_mp;
        }
        let mut food = 0.0;
        if use_.roasted_fogus {
            food = g.roasted_fogus_attack;
        }
        if use_.holiday_blessing {
            stats.pve_attack += g.holiday_blessing_attack;
        }
        let other_attack = stats.attack / (1.0 + stats.attack_increase / 100.0) - stats.gear_attack + food;
        if other_attack < 0.0 {
            return Err("stats: gear_attack is more than your Attack allows; check attack, gear_attack and attack_increase".into());
        }
        // Joins the same pile as the damage boost on the stat screen.
        if use_.battle_enhance_scroll {
            stats.pve_damage_boost += g.battle_enhance_boost;
        }
        let shard = match use_.power_shard {
            Shard::On(on) => f64::from(on) * g.power_shard,
            Shard::Percent(x) if [0.0, 5.0, 10.0].contains(&x) => x,
            Shard::Percent(x) => return Err(format!("consumables.power_shard = {x}: must be 0, 5 or 10")),
        };
        // The rules, for these levels, specialisations and numbers.
        let steps = class.skills.map(|s| {
            let (def, k) = (&class.skills[s], &skills[s]);
            // A version of a skill that is only partly charged does a part of its damage.
            let part = k.times / skills[def.button].times;
            let compile = |x: &crate::rules::StepDef| {
                let left = x.left.of(&numbers);
                let when = If { up: x.up.map(|b| (b, left)), stacks: x.stacks, down: x.down.map(|b| (b, left)) };
                Step { when, after: x.after, fx: Fx::new(&x.fx, &numbers, part, k.lasts) }
            };
            def.steps.iter().filter(|x| ok(&x.need)).map(compile).collect()
        });
        let hits = class.sources.map(|s| match &class.sources[s].damage {
            Damage::Skill(k, times) => skills[*k].hit.times(times.of(&numbers)),
            Damage::Listed => Hit::default(),
            _ => effects[&class.sources[s].name].hit,
        });
        let weapon = 1.0 + s.weapon_damage_boost / 100.0;
        let shard = if shard > 0.0 { 1.0 + (shard + s.power_shard_damage_boost / 100.0) / 100.0 } else { 1.0 };
        // A Perfect is always your highest roll, and more on top. Buffs hardly change how far that is above the average, so it is worked out without them.
        let perfect_damage = class.sources.map(|k| {
            let Some((min, max)) = s.min_attack.zip(s.max_attack) else { return g.perfect_multiplier };
            let gear = weapon * if class.sources[k].direct() { shard } else { 1.0 };
            let increase = 1.0 + stats.attack_increase / 100.0;
            let attack = (stats.gear_attack * gear + other_attack) * increase + stats.pve_attack - g.target_defense_attack;
            let (average, top) = (hits[k].with(attack), hits[k].with(attack + (max - min) / 2.0 * gear * increase));
            g.perfect_on_top * if average > 0.0 { top / average } else { 1.0 }
        });
        let volleys = class.sources.map(|s| {
            class.sources[s].volley.as_ref().map(|v| Volley {
                first: v.first,
                every: v.every,
                hits: match &v.hits {
                    Hits::Count(x) => x.of(&numbers) as u32,
                    Hits::For(x) => {
                        // At the reference speed, as the steps between hits do not depend on yours.
                        let (first, every) = (delays[v.first.at()].all, delays[v.every.unwrap().at()].all);
                        ((x.of(&numbers) - first).max(0.0) / every + 1e-9) as u32 + 1
                    }
                },
                growth: v.growth.as_ref().filter(|g| ok(&g.2)).map(|g| (g.0, g.1)),
                burn: v.burn,
            })
        });
        let burns = class.sources.map(|s| {
            let e = effects.get(&class.sources[s].name);
            class.sources[s].burns_as.zip(e).map(|(listed, e)| Burn { listed, tick: e.tick_hit, ticks: (e.duration / e.tick_every + 1e-9) as u32, every: e.tick_every })
        });
        let fates = class.sources.map(|s| {
            let x = &class.sources[s];
            Fate {
                always_crit: x.always_crit.as_ref().is_some_and(ok),
                always_multi: x.always_multi_hit.as_ref().is_some_and(ok),
                never_parried: x.never_parried.as_ref().is_some_and(ok),
                multi_hit: x.multi_hit.as_ref().filter(|m| ok(&m.0)).map_or(0.0, |m| m.1),
            }
        });
        let procs = class.sources.map(|s| {
            let x = &class.sources[s];
            let mine = class.procs.iter().enumerate().filter(|(_, p)| x.direct() && ok(&p.need) && p.counts_for(s, x.element));
            mine.map(|(id, p)| Proc {
                id,
                during: p.during.clone(),
                stacks: p.stacks,
                on_crit: p.on_crit,
                sides: p.sides,
                target_hp_below: p.target_hp_below.as_ref().map(|x| x.of(&numbers)),
                target_hp_above: p.target_hp_above.as_ref().map(|x| x.of(&numbers)),
                every: p.every.as_ref().map(|x| x.of(&numbers)),
                chance: p.chance.as_ref().map(|x| x.of(&numbers)),
                then: p.then.iter().filter(|x| ok(&x.need)).map(|x| Fx::new(&x.fx, &numbers, 1.0, 0.0)).collect(),
            })
            .collect()
        });
        let crit_matters = class.sources.map(|s| { let p: &Vec<Proc> = &procs[s]; p.iter().any(|p| p.on_crit) });
        let mods = |s: Option<Src>, stats: &[Stat]| {
            let mine = class.mods.iter().filter(|m| m.gets != Gets::Party && !m.on_screen && ok(&m.need) && s.is_none_or(|s| m.counts_for(s, class.sources[s].element)));
            mine.flat_map(|m| m.changes(stats, &numbers)).collect::<Vec<_>>()
        };
        // A step of a chain that a specialisation adds is not there without it.
        let chains: Vec<Vec<Skill>> = class.chains.iter().map(|x| x.steps.iter().copied().filter(|s| class.skills[*s].needs.is_none() || equipped[*s]).collect()).collect();
        let rules = Rules {
            gates: class.skills.map(|s| {
                let x = &class.skills[s];
                let chain = chains.iter().enumerate().find_map(|(c, x)| x.iter().position(|k| *k == s).map(|i| (c as u8, i as u8)));
                Gate { yours: equipped[s], opened: x.opened, button: x.button, during: x.during, stacks: x.stacks, uses: x.uses + unlocks.iter().filter(|u| u.skills.contains(&s)).map(|u| u.uses()).sum::<u8>(), chain, mp: skills[s].mp, fixed_gap: x.fixed_gap }
            }),
            chains: chains.clone(),
            main_chain: class.chains.iter().position(|x| x.main),
            steps,
            hits,
            volleys,
            burns,
            fates,
            procs,
            proc_count: class.procs.len(),
            crit_matters,
            hp_matters: class.mods.iter().any(|x| x.target_hp_below.is_some()),
            max_stacks: class.buffs.map(|b| class.buffs[b].stacks),
            reading: class.sources.map(|s| mods(Some(s), &[Stat::Attack, Stat::Boost, Stat::Element, Stat::SideBoost, Stat::Weapon, Stat::Defense])),
            landing: class.sources.map(|s| mods(Some(s), &[Stat::Double, Stat::CriticalHit, Stat::Taken, Stat::CritDamage, Stat::MultiHit, Stat::Perfect, Stat::Accuracy])),
            scaling: class.sources.map(|s| mods(Some(s), &[Stat::HitTimes])),
            speed: mods(None, &[Stat::Speed]),
            max_mp: mods(None, &[Stat::MaxMp]),
            cooldown: mods(None, &[Stat::Cooldown]),
            party: class.mods.iter().filter(|m| m.gets != Gets::You && ok(&m.need)).flat_map(|m| m.changes(&PARTY, &numbers)).collect(),
        };
        Ok(Model {
            class,
            weapon,
            shard,
            other_attack,
            name: c.name.clone(),
            file: String::new(),
            target: c.target.label.clone().unwrap_or(if c.target.boss { "a boss" } else { "the training dummy" }.into()),
            base_speed: 100.0 + stats.combat_speed + c.consumables.combat_speed_scroll,
            critical_hit: stats.critical_hit + if use_.crit_food { g.food } else { 0.0 },
            front: Side { attack: stats.front_attack, damage_boost: stats.front_damage_boost, critical_hit: stats.front_critical_hit, facing: Facing::Front },
            back: Side { attack: stats.back_attack, damage_boost: stats.back_damage_boost, critical_hit: stats.back_critical_hit, facing: Facing::Back },
            element: class.sources.map(|s| stats.element_boost(class.sources[s].element)),
            crit_resist: resist.crit_resist,
            accuracy: accuracy.unwrap_or(0.0) + if use_.accuracy_food { g.food } else { 0.0 },
            parry: if s.accuracy.is_some() { resist.parry } else { 0.0 },
            double: stats.double - resist.double_resist,
            multi_hit: stats.multi_hit + g.multi_hit_hidden - resist.multi_hit_resist,
            perfect: stats.perfect - resist.perfect_resist,
            perfect_damage,
            boss: c.target.boss,
            raw_defense: resist.raw_defense.unwrap_or(0.0),
            penetration: s.penetration.unwrap_or(0.0),
            known_loss: resist.defense,
            toggles,
            numbers,
            effects,
            rules,
            delays,
            stats,
            g,
            skills,
            cooldown,
            equipped,
            levels: class.skills.map(level),
            specs,
            gap,
            jitter: t.jitter,
            reference_speed: t.reference_speed,
            notes,
        })
    }
}
