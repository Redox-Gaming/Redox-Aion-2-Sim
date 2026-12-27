//! What one hit does: the game's damage formula and the luck on top of it. Knows no class, no skill and no clock.
use crate::engine::Rng;

/// Damage as the game counts it: a share of your Attack and a fixed number.
#[derive(Clone, Copy, Default)]
pub struct Hit {
    pub ratio: f64,
    pub flat: f64,
    /// How much of one cast's loss to the target's defense it carries, for effects that lower that defense.
    pub guard: f64,
}
impl Hit {
    pub fn times(self, x: f64) -> Hit {
        Hit { ratio: self.ratio * x, flat: self.flat * x, guard: self.guard * x }
    }
    pub fn with(self, attack: f64) -> f64 {
        self.ratio * attack + self.flat
    }
}

/// Everything about you and the target that a hit reads, with the buffs of that moment already added in.
pub struct Power {
    /// Attack from gear, with everything that raises only that.
    pub gear: f64,
    /// All other Attack that Attack increase raises.
    pub other: f64,
    /// Attack increase, in %.
    pub increase: f64,
    /// Attack that Attack increase does not raise: against monsters, and against bosses.
    pub pve: f64,
    /// The same, for the side you hit from.
    pub side: f64,
    /// Attack the target takes off.
    pub lost: f64,
    /// Every damage boost less the target's tolerance, in %. They add up.
    pub boost: f64,
    /// Damage boost for the side you hit from, in %. It multiplies the others.
    pub side_boost: f64,
    /// Every Element Boost that counts for this hit, in %. They add up, apart from the others.
    pub element: f64,
}
impl Power {
    /// Damage before luck. More defense than a hit has leaves nothing.
    pub fn damage(&self, hit: Hit) -> f64 {
        // Changing the order of these sums changes the last digits of every result.
        let attack = (self.gear + self.other) * (1.0 + self.increase / 100.0) + self.pve + self.side;
        hit.with(attack - self.lost).max(0.0) * (1.0 + self.boost / 100.0).max(0.0) * (1.0 + self.element / 100.0) * (1.0 + self.side_boost / 100.0)
    }
}

/// Most extra hits that Multi-Hit gives.
const EXTRA_HITS: i32 = 4;
/// Extra hits on top of a hit.
#[derive(Clone, Copy)]
pub enum MultiHit {
    /// This kind of damage cannot have them.
    Never,
    /// All of them.
    Always,
    Chance(f64),
}
/// The luck of one hit. Chances run from 0 to 1, the rest are multipliers.
pub struct Luck {
    pub crit: f64,
    /// Always a crit, without a roll.
    pub always_crit: bool,
    pub crit_damage: f64,
    pub double: f64,
    pub double_damage: f64,
    pub perfect: f64,
    pub perfect_damage: f64,
    /// Chance that the target parries it, and what is left of it then.
    pub parry: f64,
    pub parried_damage: f64,
    pub multi_hit: MultiHit,
    /// Damage with each extra hit, and the chance of one more after the first.
    pub each: f64,
    pub again: f64,
}
impl Luck {
    pub fn crits(&self, rng: &mut Rng) -> bool {
        self.always_crit || rng.f() < self.crit
    }
    /// The damage `x` with every roll made for real, and whether it was a crit.
    pub fn roll(&self, mut x: f64, rng: &mut Rng) -> (f64, bool) {
        let crit = self.crits(rng);
        if crit {
            x *= self.crit_damage;
        }
        if rng.f() < self.double {
            x *= self.double_damage;
        }
        if rng.f() < self.perfect {
            x *= self.perfect_damage;
        }
        // No roll where nothing can be parried: fights with the same seed must stay the same.
        if self.parry > 0.0 && rng.f() < self.parry {
            x *= self.parried_damage;
        }
        let extra = match self.multi_hit {
            MultiHit::Never => return (x, crit),
            MultiHit::Always => EXTRA_HITS,
            MultiHit::Chance(p) if rng.f() < p => {
                let mut n = 1;
                while n < EXTRA_HITS && rng.f() < self.again {
                    n += 1;
                }
                n
            }
            MultiHit::Chance(_) => 0,
        };
        (x * self.each.powi(extra), crit)
    }
    /// The damage `x` on average.
    pub fn average(&self, mut x: f64) -> f64 {
        let p = if self.always_crit { 1.0 } else { self.crit };
        x *= 1.0 + p * (self.crit_damage - 1.0);
        x *= 1.0 + self.double * (self.double_damage - 1.0);
        x *= 1.0 + self.perfect * (self.perfect_damage - 1.0);
        if self.parry > 0.0 {
            x *= 1.0 + self.parry * (self.parried_damage - 1.0);
        }
        let (e, a) = (self.each, self.again);
        let four = e.powi(EXTRA_HITS);
        match self.multi_hit {
            MultiHit::Never => x,
            MultiHit::Always => x * four,
            MultiHit::Chance(p) => {
                let some = (1.0 - a) * (e + a * e * e + a * a * e.powi(3)) + a.powi(3) * four;
                x * (1.0 + p * (some - 1.0))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power() -> Power {
        Power { gear: 1000.0, other: 500.0, increase: 20.0, pve: 150.0, side: 50.0, lost: 100.0, boost: 60.0, element: 10.0, side_boost: 5.0 }
    }
    fn luck(multi_hit: MultiHit) -> Luck {
        Luck { crit: 0.3, always_crit: false, crit_damage: 1.7, double: 0.2, double_damage: 2.0, perfect: 0.1, perfect_damage: 1.06, parry: 0.0, parried_damage: 0.44, multi_hit, each: 1.05, again: 0.75 }
    }
    #[test]
    fn the_formula() {
        // Attack 1500 x 1.2 + 200 - 100 = 1900, the skill 2 x that + 300, boosts x 1.6, element x 1.1, side x 1.05.
        let x = power().damage(Hit { ratio: 2.0, flat: 300.0, guard: 0.0 });
        assert!((x - 4100.0 * 1.6 * 1.1 * 1.05).abs() < 1e-9, "{x}");
        // Neither defense nor tolerance turns damage into healing.
        assert_eq!(Power { lost: 1e6, ..power() }.damage(Hit { ratio: 2.0, flat: 300.0, guard: 0.0 }), 0.0);
        assert_eq!(Power { boost: -150.0, ..power() }.damage(Hit { ratio: 2.0, flat: 300.0, guard: 0.0 }), 0.0);
    }
    #[test]
    fn many_rolls_make_the_average() {
        let mut rng = Rng::new(5);
        for l in [luck(MultiHit::Never), luck(MultiHit::Always), luck(MultiHit::Chance(0.4)), Luck { always_crit: true, ..luck(MultiHit::Chance(1.0)) }, Luck { parry: 0.3, ..luck(MultiHit::Never) }] {
            let rolled = (0..200_000).map(|_| l.roll(100.0, &mut rng).0).sum::<f64>() / 200_000.0;
            assert!((rolled / l.average(100.0) - 1.0).abs() < 0.004, "{rolled} {}", l.average(100.0));
        }
    }
    #[test]
    fn what_is_certain_is_not_rolled() {
        // Fights with the same seed stay the same only if these draw nothing.
        let left = |l: Luck| {
            let mut rng = Rng::new(5);
            l.roll(1.0, &mut rng);
            rng.bits()
        };
        let after = |n: usize| {
            let mut rng = Rng::new(5);
            for _ in 0..n {
                rng.f();
            }
            rng.bits()
        };
        assert_eq!(left(luck(MultiHit::Never)), after(3));
        assert_eq!(left(Luck { parry: 0.3, ..luck(MultiHit::Never) }), after(4));
        assert_eq!(left(luck(MultiHit::Always)), after(3));
        assert_eq!(left(luck(MultiHit::Chance(0.0))), after(4));
        assert_eq!(left(Luck { always_crit: true, ..luck(MultiHit::Never) }), after(2));
    }
}
