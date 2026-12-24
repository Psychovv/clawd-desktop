//! Os tiros no ar: como cada um sai, voa, quica, rola e onde acaba.

use super::body::step_along;
use super::{gadgets, guns, wild, Fighter, Fx, Input, War, Weapon, World, DT, HALF, JUMP_VY, STEP_MS, TALL};
use crate::geom::{clamp, round};

/// Pavio do gatinho e da dinamite.
const CAT_MS: u64 = 6000;
const DYNAMITE_MS: u64 = 4000;
/// Mergulho do passarinho.
const DIVE: f32 = 330.0;
/// Quantas batidas a estátua dá antes de sumir.
const STATUE_HITS: u16 = 9;

#[derive(Clone, Debug)]
pub struct Shell {
    pub weapon: Weapon,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// Há quanto tempo saiu (ms).
    pub age: u64,
    pub owner: usize,
    /// Passarinho mergulhando.
    pub dive: bool,
    pub grounded: bool,
    /// Quantas vezes já bateu (estátua); no trem, quem ele já pegou, um bit para cada Clawd.
    pub hits: u16,
    /// Com que idade explode, se for de pavio (ms).
    pub fuse: u64,
    /// Aonde o pombo vai.
    pub goal: (f32, f32),
}

impl Shell {
    pub(crate) fn new(weapon: Weapon, x: f32, owner: usize) -> Shell {
        let fuse = match weapon {
            Weapon::Dynamite => DYNAMITE_MS,
            Weapon::Cooker => gadgets::COOKER_MS,
            _ => guns::FUSE as u64 * 1000,
        };
        Shell { weapon, x, y: 0.0, vx: 0.0, vy: 0.0, age: 0, owner, dive: false, grounded: false, hits: 0, fuse, goal: (0.0, 0.0) }
    }

    pub(super) fn dive(&mut self) {
        if !self.dive {
            self.dive = true;
            self.vx = 0.0;
            self.vy = DIVE;
        }
    }
}

/// Como acabou o passo de um tiro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Flight {
    On,
    Boom,
    Gone,
}

impl War {
    pub(super) fn move_shells(&mut self, input: Input) {
        let mut i = 0;
        while i < self.shells.len() {
            // quem está só de passagem não voa
            let passing = match self.shells[i].weapon {
                Weapon::Train => Some(self.chug(i)),
                Weapon::Snake => Some(self.slither(i)),
                Weapon::Boulder => {
                    if self.tumble(i) {
                        i += 1;
                    }
                    continue;
                }
                _ => None,
            };
            if let Some(on) = passing {
                if on {
                    i += 1;
                } else {
                    self.shells.remove(i);
                }
                continue;
            }
            let mut s = self.shells[i].clone();
            let mut end = fly(&self.world, &self.fighters, &mut s, self.wind);
            // apertar de novo: o gatinho e a toupeira explodem na hora, o passarinho mergulha
            if s.age > 200 && input.fire && self.armed && end == Flight::On {
                match s.weapon {
                    Weapon::Cat | Weapon::Mole => end = Flight::Boom,
                    Weapon::Bird => s.dive(),
                    _ => {}
                }
            }
            if !input.fire {
                self.armed = true;
            } else if s.age <= STEP_MS {
                self.armed = false;
            }
            match end {
                Flight::On => {
                    self.burrow(&s);
                    self.shells[i] = s;
                    i += 1;
                }
                Flight::Boom => {
                    self.shells.remove(i);
                    if s.weapon == Weapon::Paper {
                        let q = |v: f32| (v * 10.0).round() / 10.0;
                        self.dig(q(s.x), q(s.y), wild::SHEET);
                        self.effect(Fx::Puff, s.x, s.y);
                        continue;
                    }
                    let (r, dmg) = s.weapon.blast();
                    let dmg = dmg * self.power(s.weapon);
                    if s.weapon == Weapon::Stink {
                        self.reek(s.x, s.y, r, dmg);
                        continue;
                    }
                    self.explode(s.x, s.y, r, dmg);
                    if s.weapon == Weapon::Statue && s.hits < STATUE_HITS {
                        // pula e cai de novo, cada vez mais fundo
                        s.hits += 1;
                        s.vy = -95.0;
                        self.shells.insert(i, s);
                        i += 1;
                    } else if s.weapon == Weapon::Triple {
                        for (vx, vy) in [(-52.0, -130.0), (0.0, -165.0), (52.0, -130.0)] {
                            self.shells.push(Shell { weapon: Weapon::Shard, y: s.y - 2.0, vx, vy, age: 0, ..s.clone() });
                        }
                    }
                }
                Flight::Gone => {
                    self.shells.remove(i);
                    if s.y >= self.world.sea {
                        self.effect(Fx::Splash, s.x, self.world.sea);
                    }
                }
            }
        }
    }
}

pub(super) fn shot(f: &Fighter, owner: usize, weapon: Weapon, power: f32, force: f32) -> Shell {
    let (dx, dy) = f.aim_dir();
    let (x, y) = f.muzzle();
    let v = force * (0.12 + 0.88 * power);
    match weapon {
        Weapon::Cat => Shell { y: f.y, vx: f.dir * 58.0, vy: -40.0, ..Shell::new(weapon, f.x + f.dir * 3.0, owner) },
        Weapon::Dynamite => Shell { y: f.y - 2.0, ..Shell::new(weapon, f.x + f.dir * 2.0, owner) },
        _ => Shell { y, vx: dx * v, vy: dy * v, ..Shell::new(weapon, x, owner) },
    }
}

/// As cinco bombas do ataque aéreo em cima de `x`.
pub(super) fn bombs(x: f32, dir: f32, owner: usize) -> [Shell; 5] {
    std::array::from_fn(|k| {
        let k = k as f32;
        Shell { y: -8.0 - 13.0 * k, vy: 130.0, ..Shell::new(Weapon::Bomb, x + dir * (k - 2.0) * 17.0, owner) }
    })
}

/// Um passo de um tiro no ar (ou do gatinho andando).
pub(super) fn fly(world: &World, fighters: &[Fighter], s: &mut Shell, wind: f32) -> Flight {
    super::toil(1);
    s.age += STEP_MS;
    let boss = !world.bulk.is_empty();
    let touches = |s: &Shell| {
        boss && world.bumps(s.x, s.y) || fighters.iter().enumerate().any(|(i, f)| {
            let own = i == s.owner && s.age < 400;
            // o gatinho só para nos inimigos
            let friend = s.weapon == Weapon::Cat && (boss || fighters[s.owner].team == f.team);
            let (cx, cy) = f.center();
            f.alive && !own && !friend && (s.x - cx).abs() <= HALF as f32 + 2.0 && (s.y - cy).abs() <= TALL as f32 / 2.0 + 2.0
        })
    };
    // (o que quica também quica no chefe, e o que gruda gruda nele)
    let hit = |x: f32, y: f32| world.land.at(round(x), round(y)) || boss && world.bumps(x, y);
    if s.weapon == Weapon::Cat {
        if s.age >= CAT_MS {
            return Flight::Boom;
        }
        let dir = s.vx.signum();
        if s.grounded {
            match step_along(world, s.x, s.y, dir * 58.0 * DT) {
                Some((x, y)) if world.support(x, y) => {
                    s.x = x;
                    s.y = y;
                }
                // parede ou buraco: pula
                _ => {
                    s.vy = -JUMP_VY;
                    s.grounded = false;
                }
            }
        }
        if !s.grounded {
            s.vy += world.gravity * DT;
            if !world.blocked(s.x + s.vx * DT, s.y) {
                s.x += s.vx * DT;
            } else if s.vy > 0.0 && world.support(s.x, s.y) {
                // não passa nem pulando: vira para o outro lado
                s.vx = -s.vx;
            }
            let n = (s.vy.abs() * DT).ceil().max(1.0);
            for _ in 0..n as i32 {
                let y = s.y + s.vy * DT / n;
                if s.vy >= 0.0 && world.support(s.x, y) {
                    s.y = y.round();
                    while world.blocked(s.x, s.y) && s.y > 0.0 {
                        s.y -= 1.0;
                    }
                    s.vy = 0.0;
                    s.grounded = true;
                    break;
                }
                if s.vy < 0.0 && world.blocked(s.x, y) {
                    s.vy = 0.0;
                    break;
                }
                s.y = y;
            }
        }
        if touches(s) {
            return Flight::Boom;
        }
        return if world.outside(s.x, s.y) { Flight::Gone } else { Flight::On };
    }

    if s.weapon == Weapon::Mole {
        return gadgets::tunnel(world, s, touches);
    }
    if s.weapon == Weapon::Sticky && s.grounded {
        let near = |d: i32| (-d..=d).any(|dx| (-d..=d).any(|dy| hit(s.x + dx as f32, s.y + dy as f32)));
        if near(2) {
            return if s.age >= s.fuse { Flight::Boom } else { Flight::On };
        }
        // a terra em que ela grudou se foi
        s.grounded = false;
    }
    if s.weapon == Weapon::Paper {
        // vai planando até o lugar dela
        (s.x, s.y) = (s.x + s.vx * DT, s.y + s.vy * DT);
        return if s.age >= s.fuse { Flight::Boom } else { Flight::On };
    }
    if s.weapon == Weapon::Snow {
        return roll(world, s, touches);
    }
    if s.weapon == Weapon::Rocket && s.age < wild::ROCKET_MS {
        s.vy = wild::thrust(s.vy) - world.gravity * DT;
    }
    if s.weapon == Weapon::Pigeon {
        if gadgets::steer(s) {
            return Flight::Boom;
        }
    } else {
        // batendo asas, o passarinho cai devagar
        s.vy += world.gravity * DT * if s.weapon == Weapon::Bird && !s.dive { 0.5 } else { 1.0 };
    }
    if matches!(s.weapon, Weapon::Bazooka | Weapon::Triple | Weapon::Stink) {
        s.vx += wind * world.gust * 95.0 * DT;
    } else if s.weapon == Weapon::Bomb {
        s.vx += wind * world.gust * 45.0 * DT;
    } else if !s.weapon.on_contact() && s.age >= s.fuse {
        return Flight::Boom;
    }
    let n = (s.vx.abs().max(s.vy.abs()) * DT).ceil().max(1.0);
    super::toil(if boss { 2 * n as u32 } else { n as u32 });
    for _ in 0..n as i32 {
        let (x, y) = (s.x + s.vx * DT / n, s.y + s.vy * DT / n);
        if s.weapon.on_contact() {
            s.x = x;
            s.y = y;
            if hit(x, y) || touches(s) {
                return Flight::Boom;
            }
            continue;
        }
        // granada: quica no que encontrar
        let (side, floor) = (hit(x, s.y), hit(s.x, y));
        if side || floor || hit(x, y) {
            if s.weapon == Weapon::Sticky {
                (s.vx, s.vy, s.grounded) = (0.0, 0.0, true);
                break;
            }
            // a panela é pesada
            let heavy = if s.weapon == Weapon::Cooker { 0.7 } else { 1.0 };
            if side || !floor {
                s.vx *= -0.45 * heavy;
            } else {
                s.vx *= 0.7 * heavy;
            }
            if floor || !side {
                s.vy *= -0.45 * heavy;
            }
            if s.vy.abs() < 14.0 {
                s.vy = 0.0;
            }
            if s.weapon == Weapon::Cooker && !s.grounded && s.vy == 0.0 && s.vx.abs() < 8.0 {
                // parou: agora apita
                (s.vx, s.grounded, s.fuse) = (0.0, true, s.age + super::WHISTLE_MS);
            }
            break;
        }
        s.x = x;
        s.y = y;
    }
    if world.outside(s.x, s.y) {
        Flight::Gone
    } else {
        Flight::On
    }
}

/// Bola de neve: cai e rola morro abaixo, até bater em alguém ou perder o embalo.
fn roll(world: &World, s: &mut Shell, touches: impl Fn(&Shell) -> bool) -> Flight {
    let hit = |x: f32, y: f32| world.land.at(x.round() as i32, y.round() as i32);
    s.vy += world.gravity * DT;
    let n = (s.vx.abs().max(s.vy.abs()) * DT).ceil().max(1.0);
    for _ in 0..n as i32 {
        let (x, y) = (s.x + s.vx * DT / n, s.y + s.vy * DT / n);
        if hit(x, y) {
            // sobe até 3 pixels de degrau; mais que isso é parede
            let Some(up) = (0..=3).find(|&up| !hit(x, y.round() - up as f32)) else { return Flight::Boom };
            let lift = |d: f32| (-12..=12).find(|&k| hit(x + d, y + k as f32)).unwrap_or(12) as f32;
            s.vx += (lift(4.0) - lift(-4.0)) * 1.6 - s.vx * 0.012;
            s.vy = s.vy.min(0.0);
            s.y = y.round() - up as f32;
            s.x = x;
            s.grounded = true;
            break;
        }
        (s.x, s.y) = (x, y);
    }
    s.vx = clamp(s.vx, -170.0, 170.0);
    if (s.age > 250 && touches(s)) || s.age > 5000 || (s.grounded && s.age > 900 && s.vx.abs() < 9.0) {
        return Flight::Boom;
    }
    if world.outside(s.x, s.y) { Flight::Gone } else { Flight::On }
}
