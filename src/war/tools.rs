//! As ferramentas: parede, furadeira, ventilador e corda. Nenhuma machuca nem acaba com a vez.

use super::{Fx, Input, War, DT};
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
/// Corda: alcance, comprimento mínimo, velocidade de subir e descer, embalo e o máximo de velocidade.
const ROPE_REACH: f32 = 140.0;
const ROPE_MIN: f32 = 10.0;
const REEL: f32 = 60.0;
const PUSH: f32 = 230.0;
const SWING_MAX: f32 = 240.0;
/// Quantas vezes dá para lançar com uma corda só, na mesma vez.
const THROWS: u8 = 5;

/// Presa em (x, y), com `len` de comprimento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    pub x: f32,
    pub y: f32,
    pub len: f32,
}

/// Arredonda como na rede, para a terra sair igual nos dois PCs.
fn q(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

impl War {
    /// Solta a corda, a furadeira e a mochila.
    pub(super) fn drop_tools(&mut self) {
        self.jet = None;
        self.drill = None;
        self.rope = None;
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

    /// Onde a corda vai prender com esta mira (`true`), ou até onde ela alcança.
    pub fn hook(&self) -> (f32, f32, bool) {
        let f = self.acting();
        let ((cx, cy), (dx, dy)) = (f.center(), f.aim_dir());
        let at = |d: f32| (cx + dx * d, cy + dy * d);
        let hit = (6..=ROPE_REACH as i32).map(|d| at(d as f32)).find(|&(x, y)| self.world.land.at(x.round() as i32, y.round() as i32));
        let (x, y) = hit.unwrap_or(at(ROPE_REACH));
        (x, y, hit.is_some())
    }

    /// Lança a corda na direção da mira. Só gasta se prender em alguma coisa.
    pub(super) fn throw_rope(&mut self) {
        let (cx, cy) = self.acting().center();
        let (x, y, caught) = self.hook();
        if !caught {
            self.effect(Fx::Puff, x, y);
            return;
        }
        if self.throws == 0 {
            self.spend();
            self.throws = THROWS;
        }
        self.throws -= 1;
        self.rope = Some(Rope { x: x.round(), y: y.round(), len: (x - cx).hypot(y - cy).max(ROPE_MIN) });
    }

    /// Pendurado: A e D embalam, W sobe, S desce.
    pub(super) fn swing(&mut self, input: Input, mut rope: Rope) {
        // a terra onde ela prendia se foi
        if !self.world.land.at(rope.x as i32, rope.y as i32) {
            self.rope = None;
            return;
        }
        let f = &mut self.fighters[self.active];
        if input.up != input.down {
            rope.len = clamp(rope.len + if input.up { -REEL } else { REEL } * DT, ROPE_MIN, ROPE_REACH);
        }
        let (cx, cy) = f.center();
        if !f.grounded && input.left != input.right {
            f.dir = if input.right { 1.0 } else { -1.0 };
            // só embala quem está pendurado embaixo de onde prendeu
            if cy > rope.y {
                f.vx += f.dir * PUSH * DT;
            }
        }
        let dist = (cx - rope.x).hypot(cy - rope.y);
        if dist > rope.len {
            let (nx, ny) = ((cx - rope.x) / dist, (cy - rope.y) / dist);
            let (x, y) = (f.x - nx * (dist - rope.len), f.y - ny * (dist - rope.len));
            if self.world.blocked(x, y) {
                // encostou no teto ou na parede: não puxa mais que isso
                rope.len = dist.min(ROPE_REACH);
            } else {
                if y < f.y - 0.2 {
                    f.grounded = false;
                }
                (f.x, f.y) = (x, y);
            }
            // esticada: só sobra a velocidade em volta de onde prendeu
            let out = f.vx * nx + f.vy * ny;
            if out > 0.0 {
                f.vx -= nx * out;
                f.vy -= ny * out;
            }
        }
        if !f.grounded {
            f.vx = clamp(f.vx * 0.998, -SWING_MAX, SWING_MAX);
            f.vy = clamp(f.vy, -SWING_MAX, SWING_MAX);
        }
        self.rope = Some(rope);
    }
}
