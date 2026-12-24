//! As coisas espalhadas pelo mapa: minas, barris e as caixas que caem de paraquedas.

use super::arms::{AMMO, LOOT};
use super::{Boost, Fighter, Fx, War, Weapon, DT, ENDLESS, STEP_MS, WEAPONS};
use crate::warmap::Spot;

/// Caixas: chance por turno, quantas ao mesmo tempo, descida e quanto cura.
pub(super) const CRATE_CHANCE: f32 = 0.85;
pub(super) const MAX_CRATES: usize = 4;
const PARACHUTE: f32 = 48.0;
pub const HEAL: i32 = 30;
/// Minas e barris por mapa.
/// (num mapa de tamanho comum; nos maiores, mais)
const MINES: usize = 4;
const BARRELS: usize = 4;
/// A mina apita antes de explodir.
const MINE_MS: u64 = 1300;

/// Coisas do mapa que explodem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// Explode quando uma explosão pega nele.
    Barrel,
    /// Apita quando alguém chega perto e explode logo depois.
    Mine,
    /// Estalactite: pendurada até uma explosão balançar. O `y` é a ponta.
    Spike,
    /// Foguete pousado: atingido, decola e cai explodindo.
    Rocket,
    /// O ídolo de ouro da Selva: quem encosta leva.
    Idol,
}

impl Thing {
    /// Raio e dano de quem explode sozinho.
    pub(super) fn blast(self) -> (f32, f32) {
        if self == Thing::Barrel { (22.0, 48.0) } else { (17.0, 42.0) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub thing: Thing,
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    /// Mina apitando: quanto falta (ms).
    pub fuse: Option<u64>,
    /// Em que vez alguém deixou esta mina (0: já era do mapa). Nessa vez ela ainda dorme.
    pub born: u32,
}

/// O que vem na caixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loot {
    Health,
    Weapon(Weapon),
    Boost(Boost),
}

/// Caixa que cai de paraquedas: quem encosta leva; se explodirem, ela explode junto.
#[derive(Clone, Copy, Debug)]
pub struct Crate {
    pub x: f32,
    /// Linha de baixo da caixa.
    pub y: f32,
    pub loot: Loot,
    pub grounded: bool,
}

impl War {
    /// Espalha as minas e os barris, longe de quem acabou de nascer.
    pub(super) fn scatter(&mut self) {
        let w = self.world.land.w as f32;
        let more = (self.world.land.w / 480 - 2).max(0) as usize;
        let mines = MINES + more;
        for i in 0..mines + BARRELS + more {
            let thing = if i < mines { Thing::Mine } else { Thing::Barrel };
            for _ in 0..30 {
                let x = (w * (0.05 + 0.9 * self.rng.next())).round();
                let tops = self.standing(x);
                if tops.is_empty() {
                    continue;
                }
                let y = tops[((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1)];
                let near = |ox: f32, oy: f32, d: f32| (ox - x).hypot(oy - y) < d;
                let holy = self.world.land.spot(Spot::Idol).is_some_and(|(ix, iy)| near(ix as f32, iy as f32, 60.0));
                if !holy && !self.fighters.iter().any(|f| near(f.x, f.y, 44.0)) && !self.props.iter().any(|p| near(p.x, p.y, 40.0)) {
                    self.props.push(Prop { thing, x, y, vy: 0.0, fuse: None, born: 0 });
                    break;
                }
            }
        }
    }

    /// Uma caixa desce onde tem chão.
    pub(super) fn drop_crate(&mut self) {
        let loot = self.loot();
        for _ in 0..20 {
            let x = (self.world.land.w as f32 * (0.06 + 0.88 * self.rng.next())).round();
            let tops = self.standing(x);
            if !tops.is_empty() {
                // na caverna ela sai do teto daquele andar
                let y = tops[((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1)] as i32;
                let roof = (0..y - 2).rev().find(|&k| self.world.land.at(x as i32, k)).map_or(0, |k| k + 1);
                self.crates.push(Crate { x, y: roof as f32, loot, grounded: false });
                return;
            }
        }
    }

    /// O que vem numa caixa.
    pub(super) fn loot(&mut self) -> Loot {
        let scarce: Vec<Weapon> = WEAPONS.into_iter().filter(|w| AMMO[w.slot()] != ENDLESS && self.rules.allows(*w) && self.works(*w)).collect();
        if self.rng.chance(0.5) || scarce.is_empty() {
            self.treat()
        } else {
            let total: f32 = scarce.iter().map(|w| f32::from(LOOT[w.slot()])).sum();
            let mut left = self.rng.next() * total;
            let pick = scarce.iter().find(|w| {
                left -= f32::from(LOOT[w.slot()]);
                left < 0.0
            });
            Loot::Weapon(*pick.unwrap_or(&scarce[0]))
        }
    }

    /// As caixas descem, afundam ou vão para quem encostar.
    pub(super) fn move_crates(&mut self) {
        let mut i = 0;
        while i < self.crates.len() {
            let c = &mut self.crates[i];
            c.grounded = self.world.support(c.x, c.y);
            if c.grounded {
                c.y = c.y.round();
            } else {
                c.y = (c.y + PARACHUTE * DT).min(c.y.floor() + 1.0);
            }
            let c = *c;
            if c.y >= self.world.sea + 2.0 {
                self.crates.remove(i);
                self.effect(Fx::Splash, c.x, self.world.sea);
                continue;
            }
            let near = |f: &Fighter| f.alive && f.hp > 0 && (f.x - c.x).abs() <= 9.0 && (f.y - c.y).abs() <= 10.0;
            if let Some(who) = self.fighters.iter().position(near) {
                let f = &mut self.fighters[who];
                match c.loot {
                    Loot::Health => (f.hp, f.poison) = ((f.hp + HEAL).min(self.rules.hp()), 0),
                    Loot::Weapon(w) => {
                        let n = &mut self.ammo[f.team][w.slot()];
                        *n = n.saturating_add(1).min(9);
                    }
                    Loot::Boost(b) => self.boost(who, b),
                }
                self.crates.remove(i);
                self.effect(Fx::Got(c.loot), c.x, c.y - 16.0);
                continue;
            }
            i += 1;
        }
    }

    /// As minas e os barris caem junto com o chão; a mina apita quando alguém chega perto.
    pub(super) fn move_props(&mut self) {
        let mut i = 0;
        while i < self.props.len() {
            let mut p = self.props[i];
            if p.thing == Thing::Spike {
                if self.drop_spike(&mut p) {
                    self.props[i] = p;
                    i += 1;
                } else {
                    self.props.remove(i);
                }
                continue;
            }
            if self.world.support(p.x, p.y) {
                p.vy = 0.0;
                p.y = p.y.round();
            } else {
                p.vy = (p.vy + self.world.gravity * DT).min(300.0);
                p.y = (p.y + p.vy * DT).min(p.y.floor() + 5.0);
                // passou do chão: volta para cima dele
                while p.vy > 0.0 && self.world.land.at(p.x as i32, p.y as i32 - 1) {
                    p.y = p.y.floor() - 1.0;
                }
            }
            if p.y >= self.world.sea + 2.0 {
                self.props.remove(i);
                self.effect(Fx::Splash, p.x, self.world.sea);
                continue;
            }
            if p.thing == Thing::Idol && self.grab((p.x, p.y)) {
                self.props.remove(i);
                continue;
            }
            if p.thing == Thing::Mine {
                p.fuse = match p.fuse {
                    Some(left) => Some(left.saturating_sub(STEP_MS)),
                    None if p.born == self.turn => None,
                    None => (self.fighters.iter().any(|f| f.alive && (f.x - p.x).abs() < 13.0 && (f.y - p.y).abs() < 11.0) || self.world.bulk.iter().any(|b| (b.x - p.x).hypot(b.y - p.y) < b.r + 9.0)).then_some(MINE_MS),
                };
            }
            if p.fuse == Some(0) {
                self.props.remove(i);
                let (r, dmg) = p.thing.blast();
                self.explode(p.x, p.y - 2.0, r, dmg);
                continue;
            }
            self.props[i] = p;
            i += 1;
        }
    }
}
