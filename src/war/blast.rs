//! O estrago: explosões, buracos na terra, dano, empurrão e o que explode junto.

use super::{tools, wild, Fighter, Fx, Thing, War, Weapon};
use crate::geom::clamp;
use crate::warmap;

/// Alcance do empurrão.
const REACH: f32 = 17.0;

impl War {
    /// Empurra quem estiver colado na frente (amigo também!).
    pub(super) fn shove(&mut self, i: usize) {
        let me = self.fighters[i].clone();
        let (dx, dy) = me.aim_dir();
        self.effect(Fx::Puff, me.x + me.dir * 9.0, me.y - 5.0);
        let hits: Vec<usize> = (0..self.fighters.len()).filter(|&j| j != i && in_reach(&me, &self.fighters[j])).collect();
        let push = Weapon::Shove.blast().1 * self.power(Weapon::Shove);
        self.jostle(push);
        for j in hits {
            let f = &mut self.fighters[j];
            f.vx = dx * 90.0 + me.dir * 90.0;
            f.vy = (dy * 130.0 - 60.0).min(-70.0);
            f.grounded = false;
            self.hurt(j, (Weapon::Shove.blast().1 * self.power(Weapon::Shove)) as i32);
        }
    }

    pub(super) fn hurt(&mut self, i: usize, dmg: i32) {
        if dmg <= 0 || !self.fighters[i].alive {
            return;
        }
        let dmg = self.block(i, dmg);
        if dmg == 0 {
            return;
        }
        let f = &mut self.fighters[i];
        let (team, lost) = (f.team, dmg.min(f.hp));
        f.hp = (f.hp - dmg).max(0);
        f.hurt_until = self.now + 700;
        let (x, y) = (f.x, f.y - 16.0);
        self.effect(Fx::Damage(dmg), x, y);
        self.drain(team, lost);
    }

    /// Abre um buraco na terra (raio negativo: parede, folha de papel ou o barco subindo; ver `wild`).
    pub fn dig(&mut self, x: f32, y: f32, r: f32) {
        let e = if r <= wild::CLOSE {
            let far = self.world.land.panes.iter().find(|p| (p[0], p[1]) == (x as i32, y as i32)).map_or(0, |p| p[2].max(p[3]));
            self.world.land.close(x as i32, y as i32);
            self.wild.done = self.turn;
            far
        } else if r <= wild::UNDO {
            self.world.land.restore(&self.origin, x as i32, y as i32, tools::UNDO_R as i32);
            tools::UNDO_R as i32 + 2
        } else if r <= wild::FLOAT {
            self.world.land.float(x as i32, y as i32);
            warmap::BOAT_REACH
        } else if r <= wild::SHEET {
            self.world.land.sheet(x, y);
            warmap::SHEET_W
        } else if r < 0.0 {
            self.world.land.wall(x, y);
            warmap::WALL_H
        } else {
            self.world.land.carve(x, y, r);
            r as i32 + 5
        };
        self.dirty.push((x as i32 - e, y as i32 - e, x as i32 + e, y as i32 + e));
        self.holes.push((x, y, r));
    }

    pub(super) fn explode(&mut self, x: f32, y: f32, r: f32, dmg: f32) {
        // arredonda como na rede, para o buraco sair igual nos dois PCs
        let q = |v: f32| (v * 10.0).round() / 10.0;
        self.dig(q(x), q(y), q(r));
        self.effect(Fx::Boom { r }, x, y);
        for i in 0..self.fighters.len() {
            let f = &mut self.fighters[i];
            let Some((force, dx, dy)) = blast_on(f, x, y, r).filter(|_| f.alive && !f.swallowed()) else { continue };
            f.vx += dx * 230.0 * force;
            f.vy += dy * 200.0 * force - 90.0 * force;
            f.grounded = false;
            f.walking = false;
            self.hurt(i, (dmg * force).round() as i32);
        }
        self.scorch(x, y, r, dmg);
        self.chain(x, y, r);
        self.stir(x, y, r);
    }

    /// Minas, barris e caixas atingidos vão junto.
    pub(super) fn chain(&mut self, x: f32, y: f32, r: f32) {
        while let Some(i) = self.props.iter().position(|p| matches!(p.thing, Thing::Barrel | Thing::Mine) && (p.x - x).hypot(p.y - 4.0 - y) < r + 5.0) {
            let p = self.props.remove(i);
            let (r, dmg) = p.thing.blast();
            self.explode(p.x, p.y - 3.0, r, dmg);
        }
        while let Some(i) = self.crates.iter().position(|c| (c.x - x).hypot(c.y - 4.0 - y) < r + 4.0) {
            let c = self.crates.remove(i);
            self.explode(c.x, c.y - 4.0, 12.0, 25.0);
        }
    }
}

pub(super) fn in_reach(me: &Fighter, f: &Fighter) -> bool {
    let dx = (f.x - me.x) * me.dir;
    f.alive && (-3.0..=REACH).contains(&dx) && (f.y - me.y).abs() <= 11.0
}

/// Força (0..1) e direção de uma explosão em alguém. `None`: longe demais.
pub(super) fn blast_on(f: &Fighter, x: f32, y: f32, r: f32) -> Option<(f32, f32, f32)> {
    let (cx, cy) = f.center();
    let d = (cx - x).hypot(cy - y);
    let reach = r * 1.7;
    if d >= reach {
        return None;
    }
    // colado leva tudo; vai caindo até a borda
    let force = clamp(1.25 * (1.0 - d / reach), 0.0, 1.0);
    let (dx, dy) = if d < 0.5 { (0.0, -1.0) } else { ((cx - x) / d, (cy - y) / d) };
    Some((force, dx, dy))
}
