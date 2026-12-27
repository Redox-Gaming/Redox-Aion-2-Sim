//! The rest of the party: how much more damage it does with your buffs. It casts nothing itself.
//! A member has your gear, that of your first build if you compare several, and somebody else's skills, and always hits from the side. What it does without you is a share of what
//! your own class does, from what players of each class do in the same fights.
use crate::config::Model;
use crate::damage::{Hit, Luck, MultiHit, Power};
use crate::rules::Stat;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Classes {
    default: Vec<String>,
    /// How much damage each class does next to the others.
    damage: BTreeMap<String, f64>,
}
impl Classes {
    pub fn parse(text: &str) -> Result<Classes, String> {
        let x: Classes = toml::from_str(text).map_err(|e| format!("party.toml:\n{e}"))?;
        match x.damage.iter().find(|(_, x)| !(1.0..=1e6).contains(*x)) {
            Some((k, x)) => Err(format!("party.toml: {k} = {x}: must be between 1 and 1000000")),
            None => Ok(x),
        }
    }
    /// `members`: names with commas between them, or `default`.
    pub fn party(self, members: &str) -> Result<Party, String> {
        let members: Vec<String> = if members == "default" { self.default } else { members.split(',').map(|x| x.trim().to_lowercase()).collect() };
        if let Some(x) = members.iter().find(|x| !self.damage.contains_key(*x)) {
            return Err(format!("--party: unknown member {x}; use default, or names with commas between them of {}", self.damage.into_keys().collect::<Vec<_>>().join(", ")));
        }
        Ok(Party { members, damage: self.damage, dps: None })
    }
}
/// Who else is there.
#[derive(Clone)]
pub struct Party {
    pub members: Vec<String>,
    damage: BTreeMap<String, f64>,
    /// What all of them do together without your buffs. Worked out from your own damage if not given.
    pub dps: Option<f64>,
}
impl Party {
    /// What they do together without your buffs, if you do `dps` and lift them this much.
    pub fn without_you(&self, class: &str, dps: f64, lift: f64) -> Result<f64, String> {
        let you = self.damage.get(class).ok_or(format!("party.toml says nothing about the class {class}"))?;
        // Players had buffs when they did it.
        Ok(self.members.iter().map(|x| self.damage[x]).sum::<f64>() / you * dps / lift)
    }
}

/// What buffs add to the stats of a member.
#[derive(Clone, Copy, Default)]
pub struct Gains([f64; Stat::MaxMp as usize + 1]);
impl Gains {
    pub fn add(&mut self, stat: Stat, x: f64) {
        self.0[stat as usize] += x;
    }
    fn of(&self, stat: Stat) -> f64 {
        self.0[stat as usize]
    }
}
impl Model {
    /// How many times its usual damage a member does with this.
    pub fn lift(&self, gains: &Gains) -> f64 {
        self.member(gains) / self.member(&Gains::default())
    }
    fn member(&self, gains: &Gains) -> f64 {
        let (g, s, add) = (&self.g, &self.stats, |x| gains.of(x));
        let loss = |raw: f64| (raw - self.penetration).max(0.0) / 10.0;
        let defense = if self.raw_defense > 0.0 { loss(self.raw_defense * (1.0 + add(Stat::Defense) / 100.0)) } else { self.known_loss };
        let hit = Hit { ratio: g.member_ratio / 100.0, flat: g.member_flat - defense, guard: 0.0 };
        // Your own toggles are on your stat screen, but not on theirs.
        let own = |x| self.toggles.of(x);
        let x = Power {
            gear: s.gear_attack * (self.weapon + add(Stat::Weapon) / 100.0) * self.shard,
            other: self.other_attack,
            increase: s.attack_increase + add(Stat::Attack),
            pve: s.pve_attack,
            side: 0.0,
            lost: g.target_defense_attack,
            boost: s.pve_damage_boost + s.damage_boost - own(Stat::Boost) + add(Stat::Boost),
            side_boost: 0.0,
            element: 0.0,
        }
        .damage(hit);
        let chance = |percent: f64| (percent / 100.0).clamp(0.0, 1.0);
        let luck = Luck {
            crit: self.crit_chance(self.critical_hit - own(Stat::CriticalHit) + add(Stat::CriticalHit)),
            always_crit: false,
            crit_damage: g.crit_base + (s.crit_damage_boost - own(Stat::CritDamage) + add(Stat::CritDamage)) / 100.0,
            double: chance(self.double + add(Stat::Double)),
            double_damage: g.double_multiplier,
            perfect: chance(self.perfect - own(Stat::Perfect) + add(Stat::Perfect)),
            perfect_damage: g.perfect_multiplier,
            parry: 0.0,
            parried_damage: 1.0,
            multi_hit: MultiHit::Chance(chance(self.multi_hit + add(Stat::MultiHit))),
            each: g.multi_hit_each,
            again: g.multi_hit_again,
        };
        // Part of what a member does waits for cooldowns, the rest for the pauses between casts.
        let left = |x: f64| (100.0 - s.cooldown_reduction - x).max(1.0);
        let casts = g.member_on_cooldown * left(0.0) / left(add(Stat::Cooldown)) + (1.0 - g.member_on_cooldown) * (self.base_speed + add(Stat::Speed)) / self.base_speed;
        luck.average(x) * (1.0 + add(Stat::Taken) / 100.0) * casts
    }
}
