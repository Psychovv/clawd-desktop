//! As ferramentas: parede, furadeira, ventilador, guarda-chuva e Reverter (a corda fica em `rope`). Nenhuma machuca nem acaba com a vez.

use super::{Fighter, Fx, Input, Twist, War, DT, HALF, TALL};
use crate::geom::clamp;
use crate::warmap::{WALL_H, WALL_W};

/// Até onde dá para pôr a parede.
pub const BUILD_REACH: f32 = 100.0;
/// Quanto a furadeira anda (pixels), com que velocidade, o raio do túnel e de quanto em quanto cava.
const DRILL_LEN: f32 = 72.0;
const DRILL_SPEED: f32 = 60.0;
const DRILL_R: f32 = 8.0;
const DRILL_STEP: f32 = 4.0;
/// Por quantas vezes o vento do ventilador fica, além desta.
const GALE_TURNS: u8 = 2;

/// Reverter: o raio e até onde alcança.
pub const UNDO_R: f32 = 26.0;
pub const UNDO_REACH: f32 = 140.0;
/// Guarda-chuva: a descida, o empurrão do vento, o que dá para manobrar e o máximo para os lados.
const FLOAT_VY: f32 = 36.0;
const FLOAT_WIND: f32 = 130.0;
const FLOAT_MAX: f32 = 105.0;
/// Quanto do dano o vampiro leva para ele.
const DRAIN: f32 = 0.8;

/// Arredonda como na rede, para a terra sair igual nos dois PCs.
fn q(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

impl Fighter {
    /// De guarda-chuva aberto: cai devagar e vai com o vento.
    pub(super) fn float(&mut self, gust: f32) {
        if self.vy > 0.0 {
            self.vy = self.vy.min((self.vy * 0.9).max(FLOAT_VY));
            self.vx = clamp(self.vx + gust * FLOAT_WIND * DT, -FLOAT_MAX, FLOAT_MAX);
        }
    }
}

impl War {
    /// O vampiro: quem joga se cura com o que tirou do outro time.
    pub(super) fn drain(&mut self, team: usize, lost: i32) {
        let max = self.rules.hp();
        let f = &self.fighters[self.active];
        if self.rules.twist() != Twist::Vampire || f.team == team || !f.alive || f.hp <= 0 || !self.rival(f.team, team) {
            return;
        }
        let gain = ((lost as f32 * DRAIN) as i32).min(max - f.hp);
        if gain > 0 {
            let f = &mut self.fighters[self.active];
            f.hp += gain;
            let (x, y) = (f.x, f.y - 16.0);
            self.effect(Fx::Heal(gain), x, y);
        }
    }

    /// Dá para reverter em volta de (x, y)? Só perto, onde mudou alguma coisa, e sem se enterrar.
    pub fn can_undo(&self, x: f32, y: f32) -> bool {
        let (me, land) = (self.acting(), &self.world.land);
        let ((cx, cy), r) = (me.center(), UNDO_R as i32);
        if (x - cx).hypot(y - cy) > UNDO_REACH || y >= self.world.sea {
            return false;
        }
        let mut changed = 0;
        for py in y as i32 - r..=y as i32 + r {
            for px in x as i32 - r..=x as i32 + r {
                if land.returns(&self.origin, x as i32, y as i32, r, px, py) {
                    let (dx, dy) = (px as f32 - me.x, me.y - py as f32);
                    if self.origin.at(px, py) && dx.abs() <= HALF as f32 + 0.5 && (0.5..TALL as f32 + 0.5).contains(&dy) {
                        return false;
                    }
                    changed += 1;
                }
            }
        }
        changed > 12
    }

    /// Volta alguma coisa neste pixel, com o círculo em (x, y)? (Para mostrar antes de usar.)
    pub fn undoes(&self, (x, y): (f32, f32), px: i32, py: i32) -> bool {
        self.origin.at(px, py) && self.world.land.returns(&self.origin, x as i32, y as i32, UNDO_R as i32, px, py)
    }

    pub(super) fn undo(&mut self, x: f32, y: f32) {
        self.dig(x.trunc(), y.trunc(), super::wild::UNDO);
        self.make_room();
        self.effect(Fx::Warp, x, y + 8.0);
    }

    /// Solta a corda, a furadeira e a mochila.
    pub(super) fn drop_tools(&mut self) {
        self.jet = None;
        self.drill = None;
        self.rope = None;
        self.bends.clear();
    }

    /// Cabe uma parede com o meio em (x, y)?
    pub fn can_build(&self, x: f32, y: f32) -> bool {
        let (cx, cy) = self.acting().center();
        let (hw, hh) = (WALL_W as f32 / 2.0, WALL_H as f32 / 2.0);
        (x - cx).hypot(y - cy) <= BUILD_REACH
            && (hw..self.world.land.w as f32 - hw).contains(&x)
            && y > hh
            && y < self.world.sea
            && !self.world.land.at(x as i32, y as i32)
            && !self.someone_in(x - hw, y - hh, x + hw, y + hh)
            && !(-5..=5).any(|k| self.world.bumps(x, y + k as f32 / 5.0 * hh))
    }

    pub(super) fn build(&mut self, x: f32, y: f32) {
        self.dig(q(x), q(y), super::wild::WALL);
        self.effect(Fx::Puff, x, y);
    }

    /// Cava na direção da mira; W e S fazem a curva.
    pub(super) fn bore(&mut self, input: Input, left: f32) {
        let f = &mut self.fighters[self.active];
        if input.left != input.right {
            f.dir = if input.right { 1.0 } else { -1.0 };
        }
        (f.vx, f.vy, f.grounded) = (0.0, 0.0, false);
        let ((dx, dy), (cx, cy)) = (f.aim_dir(), f.center());
        let (x, y) = (f.x + dx * DRILL_SPEED * DT, f.y + dy * DRILL_SPEED * DT);
        let after = left - DRILL_SPEED * DT;
        if (after / DRILL_STEP).floor() < (left / DRILL_STEP).floor() {
            self.dig(q(cx + dx * 5.0), q(cy + dy * 5.0), DRILL_R);
        }
        if !self.world.blocked(x, y) {
            let f = &mut self.fighters[self.active];
            (f.x, f.y) = (x, y);
        }
        self.drill = (after > 0.0).then_some(after);
    }

    pub(super) fn start_drill(&mut self) {
        self.drill = Some(DRILL_LEN);
    }

    /// Vento para onde ele olha, com a força que segurou; fica por mais umas vezes.
    pub(super) fn blow(&mut self, power: f32) {
        let f = self.acting();
        let (x, y, dir) = (f.x, f.y, f.dir);
        self.wind = dir * power;
        self.gale = GALE_TURNS;
        for i in 1..5 {
            self.effect(Fx::Puff, x + dir * 9.0 * i as f32, y - 5.0);
        }
    }
}
