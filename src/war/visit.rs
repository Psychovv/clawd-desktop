//! Quem passa pelo mapa de tempos em tempos, por um caminho marcado: o trem fantasma do Parque e a
//! cobra gigante da Selva. No fundo, alguém conta quantas vezes faltam; no caminho cai uma isca, e no
//! zero vem o susto.

use super::{Crate, Phase, Shell, War, Weapon};
use crate::warmap::{Car, Map};

/// De quantas em quantas vezes ele passa.
const EVERY: u32 = 5;
/// Com quantas vezes faltando cai a isca.
const BAIT: u32 = 3;

impl Map {
    /// Quem passa neste mapa.
    pub fn visitor(self) -> Option<Weapon> {
        match self {
            Map::Park => Some(Weapon::Train),
            Map::Jungle => Some(Weapon::Snake),
            _ => None,
        }
    }
}

impl War {
    /// Em quantas vezes ele passa: 1 é no fim desta. (Sai só do que os dois PCs já sabem.)
    pub fn visit_in(&self) -> Option<u32> {
        (self.map.visitor().is_some() && self.boss.is_none() && !self.world.land.rail.dots.is_empty()).then(|| EVERY - (self.turn.max(1) - 1) % EVERY)
    }

    /// Ele, se está passando agora.
    pub fn visitor(&self) -> Option<&Shell> {
        let who = self.map.visitor()?;
        self.shells.iter().find(|s| s.weapon == who)
    }

    /// Faltando três vezes, aparece um presente no caminho dele. Quem vai buscar?
    pub(super) fn bait(&mut self) {
        if self.visit_in() != Some(BAIT) {
            return;
        }
        let (land, sea) = (&self.world.land, self.world.sea);
        let cave = self.map == Map::Jungle;
        // o trem anda em cima do trilho (no looping não: ali é de cabeça para baixo); a cobra, no meio da gruta
        let flat = |c: &Car| {
            let (x, y) = (c.x as i32, c.y as i32);
            if cave { land.mat(x, y) != 0 && c.y < sea - 24.0 && self.standing(c.x).iter().any(|h| (c.y..c.y + 26.0).contains(h)) } else { c.uy < -0.93 && c.y < sea - 200.0 && land.at(x, y + 1) }
        };
        let near = (0..land.rail.dots.len()).step_by(if cave { 8 } else { 1 });
        let tops: Vec<(i32, i32)> = near.filter(|&i| land.rail.car(i as i32).as_ref().is_some_and(flat)).map(|i| land.rail.dots[i]).collect();
        if tops.is_empty() {
            return;
        }
        let (x, y) = tops[((self.rng.next() * tops.len() as f32) as usize).min(tops.len() - 1)];
        let loot = self.loot();
        self.crates.push(Crate { x: x as f32, y: (y - if cave { 4 } else { 60 }) as f32, loot, grounded: false });
    }

    /// Lá vem ele!
    pub(super) fn depart(&mut self) -> bool {
        let Some(who) = self.map.visitor() else { return false };
        let rail = &self.world.land.rail;
        let (Some(&(x, y)), Some(last)) = (rail.dots.first(), rail.ms.last()) else { return false };
        // some quando o último pedaço dele passa
        let fuse = u64::from(*last) + if who == Weapon::Snake { 800 } else { 350 };
        self.shells.push(Shell { y: y as f32, fuse, ..Shell::new(who, x as f32, self.active) });
        true
    }

    /// Este lugar fica no caminho de quem sai no fim desta vez?
    pub fn on_the_line(&self, x: f32, y: f32) -> bool {
        if self.boss.is_some() {
            return self.marked(x, y);
        }
        if self.visit_in() != Some(1) || !matches!(self.phase, Phase::Turn { .. }) {
            return false;
        }
        let rail = &self.world.land.rail;
        if self.map == Map::Jungle {
            return rail.dots.iter().any(|&(rx, ry)| (x - rx as f32).hypot(y - 4.5 - ry as f32) < 20.0);
        }
        rail.dots.iter().enumerate().any(|(i, &(rx, ry))| {
            let (dx, dy) = (x - rx as f32, y - ry as f32);
            // do lado do trilho em que ele anda
            dx.abs() < 24.0 && dy.abs() < 24.0 && rail.car(i as i32).is_some_and(|c| (dx * c.dx + dy * c.dy).abs() < 14.0 && (-6.0..20.0).contains(&(dx * c.ux + dy * c.uy)))
        })
    }
}

