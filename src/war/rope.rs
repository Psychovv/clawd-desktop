//! A corda ninja: prende onde a mira aponta, dobra nas quinas da terra, ganha velocidade quando
//! encurta e faz quem está pendurado quicar nas paredes em vez de grudar nelas.

use super::{Fx, Input, War, DT, STEP_UP};
use crate::geom::clamp;

/// Alcance, comprimento mínimo, velocidade de subir e descer, embalo e o máximo de velocidade (para os
/// lados e na vertical: cair pendurado não chega a machucar).
const REACH: f32 = 170.0;
const SHORT: f32 = 10.0;
const REEL: f32 = 95.0;
const PUSH: f32 = 250.0;
const SWING_MAX: (f32, f32) = (290.0, 240.0);
/// Quantas vezes dá para lançar com uma corda só, na mesma vez.
const THROWS: u8 = 8;
/// Quantas quinas ela dobra ao mesmo tempo.
pub const BENDS: usize = 10;
/// Quicando na parede e no teto: quanto do embalo volta. Mais devagar que `SOFT`, só encosta.
const BOUNCE: f32 = 0.6;
const SOFT: f32 = 22.0;

/// Presa em (x, y), com `len` de comprimento daí até a mão.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    pub x: f32,
    pub y: f32,
    pub len: f32,
}

/// Uma quina que ficou para trás: onde a corda estava presa antes de dobrar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub x: f32,
    pub y: f32,
    /// Quanto da corda ficou entre ela e a próxima.
    pub(super) seg: f32,
    /// Para que lado a corda dobrou ali: voltando para o outro, ela desdobra.
    pub(super) side: f32,
}

impl Bend {
    /// Uma quina que veio pela rede: só para o desenho.
    pub(crate) fn seen(x: f32, y: f32) -> Bend {
        Bend { x, y, seg: 0.0, side: 0.0 }
    }
}

/// Para que lado de a→b fica o caminho b→c.
fn turn(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)
}

impl War {
    /// Onde a corda vai prender com esta mira (`true`), ou até onde ela alcança.
    pub fn hook(&self) -> (f32, f32, bool) {
        let f = self.acting();
        let ((cx, cy), (dx, dy)) = (f.center(), f.aim_dir());
        let at = |d: f32| (cx + dx * d, cy + dy * d);
        let hit = (6..=REACH as i32).map(|d| at(d as f32)).find(|&(x, y)| self.world.land.at(x.round() as i32, y.round() as i32));
        let (x, y) = hit.unwrap_or(at(REACH));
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
        self.bends.clear();
        self.rope = Some(Rope { x: x.round(), y: y.round(), len: (x - cx).hypot(y - cy).max(SHORT) });
    }

    /// A última terra no caminho de (x, y) até o corpo em `to`: é a quina onde a corda dobra.
    fn snag(&self, (x, y): (f32, f32), to: (f32, f32)) -> Option<(f32, f32)> {
        let far = (to.0 - x).hypot(to.1 - y);
        let (dx, dy) = ((x - to.0) / far, (y - to.1) / far);
        // (colado na mão e colado no gancho não conta)
        (5..(far - 4.0) as i32).map(|d| ((to.0 + dx * d as f32).round(), (to.1 + dy * d as f32).round())).find(|&(x, y)| self.world.land.at(x as i32, y as i32))
    }

    /// Dobra a corda na quina que entrou no caminho, ou desdobra a última quando ele volta.
    fn wrap(&mut self, rope: &mut Rope) {
        let f = self.acting();
        let (at, v) = (f.center(), (f.vx, f.vy));
        if let Some(b) = self.bends.last().copied() {
            let back = turn((b.x, b.y), (rope.x, rope.y), at) * b.side <= 0.0;
            if back && self.snag((b.x, b.y), at).is_none() {
                self.bends.pop();
                *rope = Rope { x: b.x, y: b.y, len: rope.len + b.seg };
                return;
            }
        }
        if self.bends.len() >= BENDS {
            return;
        }
        let Some((x, y)) = self.snag((rope.x, rope.y), at) else { return };
        let seg = (x - rope.x).hypot(y - rope.y);
        // girando para este lado em volta da quina
        let side = (x - rope.x) * v.1 - (y - rope.y) * v.0;
        self.bends.push(Bend { x: rope.x, y: rope.y, seg, side });
        *rope = Rope { x, y, len: (rope.len - seg).max(SHORT) };
    }

    /// Pendurado: A e D embalam, W sobe, S desce.
    pub(super) fn swing(&mut self, input: Input, mut rope: Rope) {
        // a terra onde ela prendia se foi: a quina some, o gancho solta
        let holds = |x: f32, y: f32| self.world.land.at(x as i32, y as i32);
        if !self.bends.first().map_or(holds(rope.x, rope.y), |b| holds(b.x, b.y)) {
            self.rope = None;
            return;
        }
        if !holds(rope.x, rope.y) {
            if let Some(b) = self.bends.pop() {
                rope = Rope { x: b.x, y: b.y, len: rope.len + b.seg };
            }
        }
        self.wrap(&mut rope);
        let most = REACH - self.bends.iter().map(|b| b.seg).sum::<f32>();
        let f = &mut self.fighters[self.active];
        let (cx, cy) = f.center();
        if input.up != input.down {
            let was = rope.len;
            rope.len = clamp(was + if input.up { -REEL } else { REEL } * DT, SHORT, most.max(SHORT));
            if rope.len < was && !f.grounded && (cx - rope.x).hypot(cy - rope.y) > was - 1.0 {
                // encurtou: gira mais depressa, como quem recolhe os braços
                (f.vx, f.vy) = (f.vx * was / rope.len, f.vy * was / rope.len);
            }
        }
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
                rope.len = dist.min(REACH);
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
            f.vx = clamp(f.vx * 0.999, -SWING_MAX.0, SWING_MAX.0);
            f.vy = clamp(f.vy, -SWING_MAX.1, SWING_MAX.1);
        }
        self.rope = Some(rope);
    }

    /// Bateu numa parede pendurado: sobe um degrau baixo, ou quica de volta.
    pub(super) fn kick_off(&mut self, sx: f32) {
        let f = &mut self.fighters[self.active];
        let step = (1..=STEP_UP).map(|up| f.y - up as f32).find(|&y| !self.world.blocked(f.x + sx, y));
        match step {
            Some(y) => (f.x, f.y) = (f.x + sx, y),
            None => f.vx = rebound(f.vx),
        }
    }
}

/// O que sobra do embalo, para o outro lado.
pub(super) fn rebound(v: f32) -> f32 {
    if v.abs() < SOFT { 0.0 } else { -v * BOUNCE }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{flat, none, run, tool};
    use super::*;
    use crate::war::Weapon;

    /// Pendurado num teto, bem no alto, sem nada embaixo.
    fn hanging(aim: f32) -> War {
        let mut war = flat();
        war.world.land.rect(0, 60, 640, 10, 1);
        war.world.land.rect(75, 120, 500, 220, 0);
        for f in &mut war.fighters[1..] {
            f.x = 620.0;
        }
        tool(&mut war, Weapon::Rope, aim);
        assert!(war.rope.is_some());
        war
    }

    fn total(war: &War) -> f32 {
        war.rope.unwrap().len + war.bends.iter().map(|b| b.seg).sum::<f32>()
    }

    #[test]
    fn it_wraps_around_a_corner_and_unwraps_coming_back() {
        let mut war = hanging(70.0);
        run(&mut war, 40, Input { up: true, ..none() });
        // uma coluna fina desce do teto, logo depois de onde ele está
        let (x, r) = (war.acting().x, war.rope.unwrap());
        for px in (r.x.max(x) + 14.0) as i32..(r.x.max(x) + 18.0) as i32 {
            (70..104).for_each(|py| war.world.land.set(px, py, 1));
        }
        war.rope.as_mut().unwrap().len = 75.0;
        let whole = total(&war);
        let (mut most, mut back) = (0, false);
        for i in 0..900 {
            let vx = war.acting().vx;
            war.step(Input { right: vx >= 0.0, left: vx < 0.0, ..none() });
            most = most.max(war.bends.len());
            back |= most > 0 && war.bends.is_empty();
            assert!((total(&war) - whole).abs() < 14.0, "{i}: {} de {whole}", total(&war));
            let (cx, cy) = war.acting().center();
            let r = war.rope.unwrap();
            assert!((cx - r.x).hypot(cy - r.y) < r.len + 5.0, "não estica");
        }
        assert!(most > 0 && back, "{most} {back}");
        assert!(war.acting().alive && war.acting().hp == 100);
    }

    #[test]
    fn the_wall_throws_you_back() {
        let mut war = hanging(60.0);
        run(&mut war, 30, Input { up: true, ..none() });
        let wall = war.acting().x as i32 + 45;
        for px in wall..wall + 12 {
            (70..340).for_each(|py| war.world.land.set(px, py, 1));
        }
        let mut kicked = false;
        for _ in 0..500 {
            let was = war.acting().vx;
            war.step(Input { right: was >= 0.0, left: was < 0.0, ..none() });
            kicked |= was > 40.0 && war.acting().vx < -20.0;
            assert!(!war.world.blocked(war.acting().x, war.acting().y));
        }
        assert!(kicked);
    }

    #[test]
    fn climbing_makes_the_swing_faster_and_letting_go_keeps_it() {
        let mut war = hanging(60.0);
        run(&mut war, 20, Input { up: true, ..none() });
        for _ in 0..200 {
            let vx = war.acting().vx;
            war.step(Input { right: vx >= 0.0, left: vx < 0.0, ..none() });
        }
        while war.acting().vx < 60.0 || (war.acting().x - war.rope.unwrap().x).abs() > 6.0 {
            war.step(none());
        }
        let mut other = war.clone();
        run(&mut war, 12, Input { up: true, ..none() });
        run(&mut other, 12, none());
        let speed = |w: &War| w.acting().vx.hypot(w.acting().vy);
        assert!(speed(&war) > speed(&other) * 1.1, "{} {}", speed(&war), speed(&other));
        // soltou: voa com o embalo que tinha
        let vx = other.acting().vx;
        other.step(Input { fire: true, ..none() });
        run(&mut other, 10, none());
        assert!(other.rope.is_none() && (other.acting().vx - vx).abs() < 25.0);
    }

    #[test]
    fn it_reaches_far_and_can_be_thrown_many_times() {
        let mut war = hanging(80.0);
        for n in 1..THROWS {
            war.step(Input { fire: true, ..none() });
            assert!(war.rope.is_none(), "{n}");
            war.step(none());
            war.step(Input { fire: true, ..none() });
            assert!(war.rope.is_some(), "{n}");
            run(&mut war, 12, Input { up: true, ..none() });
        }
        assert_eq!(war.throws, 0);
        assert!(!war.acting().grounded);
    }
}
