//! O peso das coisas: fumaça, faíscas, terra e gotas, a tremida da câmera, as lápides e a arma na
//! mão. É só enfeite: nasce do que aparece no jogo e não muda nada nele (nem passa pela rede).

use super::scene::Light;
use super::{ball, dot, mix, px, speck, theme, Side, DARK, ORANGE, OUTLINE, RED, WHITE, YELLOW};
use crate::canvas::Canvas;
use crate::rng::Rng;
use crate::war::{Fighter, Fx, Phase, War, Weapon};

/// No máximo tantas partículas de uma vez.
const BITS: usize = 420;
/// A tremida acaba nisto (ms).
const SHAKE_MS: f32 = 340.0;
/// De quanto em quanto tempo quem voa solta um pedaço de rastro.
const TRAIL_MS: f32 = 30.0;
/// Clarão da explosão (ms).
const FLASH_MS: f32 = 300.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Smoke,
    Dirt,
    Spark,
    Drop,
}

#[derive(Clone)]
struct Bit {
    kind: Kind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    color: u32,
}

struct Grave {
    x: f32,
    y: f32,
    vy: f32,
}

pub(super) struct Juice {
    /// Efeitos do jogo que já viraram partículas.
    seen: Vec<(u64, i32, i32)>,
    bits: Vec<Bit>,
    graves: Vec<Option<Grave>>,
    alive: Vec<bool>,
    /// Força da tremida (pixels) e há quanto tempo.
    shake: (f32, f32),
    rng: Rng,
    at: u64,
    /// Tempo guardado para o próximo pedaço de rastro (ms).
    trail: f32,
    /// Efeitos reduzidos: sem tremida nem clarão.
    calm: bool,
}

impl Juice {
    pub fn new(war: &War) -> Juice {
        Juice {
            seen: Vec::new(),
            bits: Vec::new(),
            graves: war.fighters.iter().map(|_| None).collect(),
            alive: war.fighters.iter().map(|f| f.alive).collect(),
            shake: (0.0, SHAKE_MS),
            rng: Rng::new(war.now ^ 0x51ab),
            at: war.now,
            trail: 0.0,
            calm: false,
        }
    }

    fn around(&mut self, by: f32) -> f32 {
        (self.rng.next() * 2.0 - 1.0) * by
    }

    fn add(&mut self, bit: Bit) {
        if self.bits.len() < BITS {
            self.bits.push(bit);
        }
    }

    /// O tempo passou no jogo: olha o que é novo e mexe tudo.
    pub fn tick(&mut self, war: &War, calm: bool) {
        self.calm = calm;
        let ms = war.now.saturating_sub(self.at).min(100) as f32;
        self.at = war.now;
        let new: Vec<_> = war.effects.iter().map(|e| (e.at, e.x as i32, e.y as i32)).collect();
        for (e, _) in war.effects.iter().zip(&new).filter(|(_, k)| !self.seen.contains(k)).collect::<Vec<_>>() {
            self.burst(war, e.fx, e.x, e.y);
        }
        self.seen = new;
        // o rastro sai no mesmo passo com 30 ou 60 quadros por segundo
        self.trail += ms;
        if self.trail >= TRAIL_MS {
            self.trail %= TRAIL_MS;
            self.trails(war);
        }
        self.shake.1 += ms;
        if (war.visitor().is_some() || war.boulder().is_some()) && self.power() < 0.8 {
            self.shake = (0.9, 0.0);
        }
        self.fall(war, ms / 1000.0);
        self.bury(war, ms / 1000.0);
    }

    fn burst(&mut self, war: &War, fx: Fx, x: f32, y: f32) {
        let th = theme(war.map);
        match fx {
            Fx::Boom { r } => {
                if r > 9.0 && r * 0.17 > self.power() {
                    self.shake = ((r * 0.17).min(5.0), 0.0);
                }
                for i in 0..(r * 0.7) as i32 + 3 {
                    let (dx, dy) = (self.around(r * 0.8), self.around(r * 0.7));
                    let tone = mix(0xff2b2830, 0xff8d8892, self.rng.next());
                    let bit = Bit { kind: Kind::Smoke, x: x + dx, y: y + dy, vx: dx * 1.2, vy: dy * 0.8 - 14.0, age: -40.0 * (i % 4) as f32, life: 800.0 + 900.0 * self.rng.next(), size: 2.5 + r * 0.13, color: tone };
                    self.add(bit);
                }
                for i in 0..(r * 1.1) as i32 + 4 {
                    let turn = self.around(1.45) - std::f32::consts::FRAC_PI_2;
                    let v = 50.0 + r * 5.0 * self.rng.next();
                    let (vx, vy) = (turn.cos() * v, turn.sin() * v);
                    let spark = i % 4 == 0;
                    let (kind, color) = if spark { (Kind::Spark, YELLOW) } else { (Kind::Dirt, th.dirt[i as usize % 3]) };
                    let bit = Bit { kind, x, y, vx, vy, age: 0.0, life: if spark { 420.0 } else { 1100.0 } + 500.0 * self.rng.next(), size: if spark { 1.2 } else { 1.0 + 1.6 * self.rng.next() }, color };
                    self.add(bit);
                }
            }
            Fx::Gas { r } => {
                // a nuvem de fedor, que demora para ir embora
                for i in 0..34 {
                    let (dx, dy) = (self.around(r * 1.2), self.around(r * 0.8) - 2.0);
                    let color = [0xff84a332, 0xffa3c94a, 0xff65801f][i as usize % 3];
                    let bit = Bit { kind: Kind::Smoke, x: x + dx, y: y + dy, vx: dx * 0.8, vy: dy * 0.4, age: -30.0 * (i % 5) as f32, life: 1300.0 + 1200.0 * self.rng.next(), size: 3.0 + r * 0.1, color };
                    self.add(bit);
                }
            }
            Fx::Splash => {
                for i in 0..26 {
                    let (vx, up) = (self.around(48.0), self.rng.next());
                    let bit = Bit { kind: Kind::Drop, x: x + vx * 0.06, y, vx, vy: -50.0 - 105.0 * up * (1.0 - vx.abs() / 80.0), age: 0.0, life: 1500.0, size: 1.0 + 1.4 * self.rng.next(), color: if i % 3 == 0 { WHITE } else { th.foam } };
                    self.add(bit);
                }
            }
            _ => {}
        }
    }

    /// Rastro de quem voa soltando fumaça ou faísca.
    fn trails(&mut self, war: &War) {
        let th = theme(war.map);
        for s in &war.shells {
            let (kind, life, size, color) = match s.weapon {
                Weapon::Stink => (Kind::Smoke, 700.0, 1.4, 0xffa3c94a),
                Weapon::Mole if s.dive => (Kind::Dirt, 420.0, 1.6, th.dirt[(s.hits % 3) as usize]),
                Weapon::Cooker if s.whistling() => (Kind::Smoke, 600.0, 2.0, 0xfff1f5f9),
                Weapon::Bazooka | Weapon::Bomb => (Kind::Smoke, 520.0, 1.6, 0xffc9c8d2),
                Weapon::Rocket if s.vy < 0.0 => (Kind::Smoke, 1100.0, 4.0, 0xff9a97a6),
                Weapon::Ember => (Kind::Spark, 340.0, 1.2, ORANGE),
                Weapon::Train => (Kind::Smoke, 900.0, 3.0, 0xff7fe0a8),
                // esperando, esfarela o teto; rolando, levanta pó
                Weapon::Boulder if s.grounded => (Kind::Smoke, 700.0, 2.2, 0xffa79c7c),
                Weapon::Boulder => (Kind::Dirt, 900.0, 1.4, 0xffb0a684),
                // cavando, espirra terra; na água, gotas
                Weapon::Snake if war.world.land.at(s.x as i32, s.y as i32) => (Kind::Dirt, 900.0, 2.0, th.dirt[1]),
                Weapon::Snake if s.y > war.world.sea - 30.0 => (Kind::Drop, 900.0, 1.6, th.foam),
                Weapon::Grenade | Weapon::Sticky | Weapon::Dynamite | Weapon::Cat if self.rng.chance(0.4) => (Kind::Spark, 220.0, 0.9, YELLOW),
                _ => continue,
            };
            let up = match s.weapon {
                Weapon::Grenade | Weapon::Sticky => 5.0,
                Weapon::Cooker => 8.0,
                Weapon::Dynamite => 9.0,
                Weapon::Cat => 12.0,
                Weapon::Rocket => -14.0,
                Weapon::Train => 20.0,
                _ => 0.0,
            };
            let bit = Bit { kind, x: s.x - s.vx * 0.012, y: s.y - up - s.vy * 0.012, vx: self.around(8.0), vy: self.around(8.0), age: 0.0, life, size, color };
            self.add(bit);
        }
    }

    fn fall(&mut self, war: &War, dt: f32) {
        let (land, sea, wind) = (&war.world.land, war.world.sea, war.wind);
        for b in &mut self.bits {
            b.age += dt * 1000.0;
            if b.age < 0.0 {
                continue;
            }
            match b.kind {
                Kind::Smoke => {
                    // freia, sobe e vai com o vento
                    let keep = (1.0 - 2.6 * dt).max(0.0);
                    b.vx = b.vx * keep + wind * 90.0 * dt;
                    b.vy = b.vy * keep - 16.0 * dt;
                }
                Kind::Dirt | Kind::Spark | Kind::Drop => b.vy += if b.kind == Kind::Spark { 120.0 } else { 260.0 } * dt,
            }
            let (x, y) = (b.x + b.vx * dt, b.y + b.vy * dt);
            if b.kind == Kind::Dirt && b.vy > 0.0 && land.at(x as i32, y as i32) {
                // caiu: fica um instante no chão
                (b.vx, b.vy) = (0.0, 0.0);
                b.age += dt * 1500.0;
                continue;
            }
            if y > sea && b.kind != Kind::Smoke {
                b.age = b.life;
            }
            (b.x, b.y) = (x, y);
        }
        self.bits.retain(|b| b.age < b.life);
    }

    /// Quem ficou sem vida ganha uma lápide, que cai se o chão sumir.
    fn bury(&mut self, war: &War, dt: f32) {
        for (i, f) in war.fighters.iter().enumerate() {
            let Some(was) = self.alive.get_mut(i) else { return };
            if std::mem::replace(was, f.alive) && !f.alive && f.hp <= 0 && f.y < war.world.sea - 2.0 && (4.0..war.world.land.w as f32 - 4.0).contains(&f.x) {
                self.graves[i] = Some(Grave { x: f.x, y: f.y, vy: 0.0 });
            }
        }
        for slot in &mut self.graves {
            let Some(g) = slot else { continue };
            let under = |y: f32| (-2..=2).any(|d| war.world.land.at(g.x as i32 + d, y as i32));
            let mut left = (g.vy + 300.0 * dt) * dt;
            g.vy += 300.0 * dt;
            while left > 0.0 && !under(g.y + 1.0) {
                g.y += left.min(1.0);
                left -= 1.0;
            }
            if under(g.y + 1.0) {
                g.vy = 0.0;
            }
            if g.y > war.world.sea + 8.0 {
                *slot = None;
            }
        }
    }

    /// Ainda tem fumaça, terra ou tremida para acabar?
    pub fn busy(&self) -> bool {
        !self.bits.is_empty() || self.power() > 0.0
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.bits.len()
    }

    #[cfg(test)]
    pub fn buried(&self) -> usize {
        self.graves.iter().flatten().count()
    }

    fn power(&self) -> f32 {
        self.shake.0 * (1.0 - self.shake.1 / SHAKE_MS).max(0.0)
    }

    /// Quanto a câmera sai do lugar agora.
    pub fn jolt(&self) -> (i32, i32) {
        if self.calm {
            return (0, 0);
        }
        let (p, t) = (self.power(), self.shake.1);
        ((p * (t / 17.0).sin()).round() as i32, (p * (t / 13.0 + 1.0).cos()).round() as i32)
    }

    /// Tudo o que ilumina o mapa agora.
    pub fn lights(&self, war: &War) -> Vec<Light> {
        let mut all: Vec<Light> = Vec::new();
        for e in &war.effects {
            let age = war.now.saturating_sub(e.at) as f32;
            if let Fx::Boom { r } = e.fx {
                if age < FLASH_MS && !self.calm {
                    all.push(Light { x: e.x, y: e.y, r: r * 3.6, power: 1.0 - age / FLASH_MS, color: 0xffffc861 });
                }
            }
        }
        for s in &war.shells {
            let (r, power) = match s.weapon {
                Weapon::Ember => (16.0, 0.5),
                Weapon::Rocket => (46.0, 0.7),
                Weapon::Train => {
                    all.push(Light { x: s.x, y: s.y - 9.0, r: 52.0, power: 0.55, color: 0xff7dffb0 });
                    continue;
                }
                Weapon::Bazooka => (12.0, 0.4),
                Weapon::Snake => (34.0, 0.35),
                _ => continue,
            };
            all.push(Light { x: s.x, y: s.y, r, power, color: 0xffff9a3c });
        }
        all.truncate(12);
        all.extend(super::idol::glow(war));
        all
    }

    /// Atrás dos Clawds: as lápides.
    pub fn graves(&self, c: &mut Canvas, war: &War, sides: &[Side; 2], s: i32) {
        for (g, f) in self.graves.iter().zip(&war.fighters) {
            let Some(g) = g else { continue };
            let (x, y) = (g.x.round(), g.y.round() + 1.0);
            let mut r = |x0: f32, y0: f32, w: f32, h: f32, color: u32| c.fill(px(x + x0, s), px(y + y0, s), px(x + x0 + w, s), px(y + y0 + h, s), color);
            r(-5.0, -10.0, 10.0, 10.0, OUTLINE);
            r(-4.0, -11.0, 8.0, 11.0, OUTLINE);
            r(-4.0, -9.0, 8.0, 9.0, 0xff8f93a3);
            r(-3.0, -10.0, 6.0, 1.0, 0xffb3b7c6);
            r(-4.0, -9.0, 1.0, 9.0, 0xffb3b7c6);
            r(3.0, -9.0, 1.0, 9.0, 0xff6c7080);
            // uma cruz e uma flor da cor do time
            r(-1.0, -8.0, 2.0, 5.0, 0xff5b5f70);
            r(-2.0, -7.0, 4.0, 1.0, 0xff5b5f70);
            r(5.0, -3.0, 1.0, 3.0, 0xff3f9b4b);
            r(4.0, -5.0, 3.0, 2.0, sides[f.team].color);
        }
    }

    /// Na frente de tudo: terra, gotas, faíscas e fumaça.
    pub fn draw(&self, c: &mut Canvas, s: i32) {
        for b in self.bits.iter().filter(|b| b.age >= 0.0) {
            let k = b.age / b.life;
            match b.kind {
                Kind::Smoke => {
                    let a = ((1.0 - k) * (1.0 - k) * 190.0) as u32;
                    ball(c, b.x, b.y, (b.size * (0.7 + 0.8 * k)).max(1.0), a << 24 | (b.color & 0xffffff), s);
                }
                Kind::Spark => dot(c, b.x, b.y, b.size, if k < 0.5 { b.color } else { (0xe0 - (k * 150.0) as u32) << 24 | (ORANGE & 0xffffff) }, s),
                Kind::Dirt | Kind::Drop => {
                    let a = ((1.0 - k) * 3.0).min(1.0) * (b.color >> 24) as f32;
                    dot(c, b.x, b.y, b.size, (a as u32) << 24 | (b.color & 0xffffff), s);
                }
            }
        }
    }
}

/// Explosão: clarão, bola de fogo que se desfaz e o anel do choque.
pub(super) fn boom(c: &mut Canvas, (x, y): (f32, f32), r: f32, age: f32, calm: bool, s: i32) {
    if age < 60.0 && !calm {
        return ball(c, x, y, r * (0.7 + age / 100.0), WHITE, s);
    }
    if age < 420.0 {
        let grow = (0.6 + age / 200.0).min(1.0);
        let left = 1.0 - (age - 60.0).max(0.0) / 360.0;
        let a = ((left * 1.6).min(1.0) * 255.0) as u32;
        // bolas em volta, encolhendo: o fogo se parte em pedaços
        for (n, (size, color)) in [(1.0f32, 0xffc2410cu32), (0.84, ORANGE), (0.6, YELLOW), (0.34, 0xfffff7d6)].into_iter().enumerate() {
            for i in 0..6 {
                let turn = i as f32 * 1.257 + r;
                // a última é a do meio, que tapa o buraco entre as outras
                let off = if i == 5 { 0.0 } else { r * 0.42 * grow * (1.2 - left * 0.4) };
                let part = r * 0.62 * size * grow * (0.35 + 0.65 * left) * (0.85 + (speck(i, r as i32) % 30) as f32 / 100.0);
                if n < 3 || left > 0.55 {
                    ball(c, x + turn.cos() * off, y + turn.sin() * off - 5.0 * (1.0 - left), part, a << 24 | (color & 0xffffff), s);
                }
            }
        }
    }
    if age < 260.0 && !calm {
        let k = age / 260.0;
        ring(c, x, y, r * (0.9 + 1.5 * k), (((1.0 - k) * 200.0) as u32) << 24 | 0xffffff, s);
    }
}

/// Anel de um pixel de sprite.
fn ring(c: &mut Canvas, x: f32, y: f32, r: f32, color: u32, s: i32) {
    let n = (r * 5.0) as i32;
    let mut last = (i32::MIN, 0);
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let at = ((x + a.cos() * r).round() as i32, (y + a.sin() * r).round() as i32);
        if at != last {
            c.fill(at.0 * s, at.1 * s, (at.0 + 1) * s, (at.1 + 1) * s, color);
            last = at;
        }
    }
}

/// O que quem joga tem na mão, apontando para a mira.
pub(super) fn held(c: &mut Canvas, war: &War, f: &Fighter, side: &Side, s: i32) {
    let idle = war.jet.is_none() && war.rope.is_none() && war.drill.is_none() && f.flip_at.is_none() && war.now >= f.hurt_until;
    if !matches!(war.phase, Phase::Turn { .. }) || !idle || f.hp <= 0 {
        return;
    }
    let ((cx, cy), (dx, dy)) = (f.center(), f.aim_dir());
    // andando, a arma balança um pouco
    let (cx, cy) = (cx + f.dir * 1.5, cy + 1.2);
    let cy = cy + if f.walking { ((war.now / 120 % 2) as f32) * 0.8 } else { 0.0 };
    let mut line = |from: f32, to: f32, thick: f32, off: f32, color: u32| {
        let n = ((to - from) / 0.7).ceil().max(1.0) as i32;
        for i in 0..=n {
            let d = from + (to - from) * i as f32 / n as f32;
            // `off`: para o lado de baixo da arma
            dot(c, cx + dx * d - dy * off * f.dir, cy + dy * d + dx * off * f.dir, thick, color, s);
        }
    };
    let pull = war.charge.unwrap_or(0.0);
    match war.weapon {
        Weapon::Bazooka => {
            line(-3.0, 9.5, 4.0, 0.0, OUTLINE);
            line(-2.6, 8.5, 2.6, 0.0, 0xff5d7a4a);
            line(-2.6, 8.5, 0.9, -0.8, 0xff86a86c);
            line(8.4, 9.2, 3.2, 0.0, 0xff2f3a2a);
        }
        Weapon::Shotgun => {
            line(-2.6, 11.0, 2.8, 0.0, OUTLINE);
            line(1.0, 10.6, 1.2, -0.4, 0xffaab2c0);
            line(1.0, 10.0, 1.0, 0.7, 0xff6b7280);
            line(-2.4, 1.0, 1.8, 0.4, 0xff9a6236);
        }
        Weapon::Drill => {
            line(2.0, 12.0, 4.6, 0.0, OUTLINE);
            line(2.0, 6.0, 3.4, 0.0, YELLOW);
            line(6.0, 9.0, 2.4, 0.0, 0xff9ca3af);
            line(9.0, 12.0, 1.4, 0.0, 0xffe5e7eb);
        }
        Weapon::Rope => {
            line(2.0, 10.0, 3.4, 0.0, OUTLINE);
            line(2.0, 7.0, 2.0, 0.0, 0xff9a6b35);
            line(7.0, 9.6, 1.6, 0.0, 0xffcbd5e1);
            line(8.4, 8.8, 1.2, 1.8, 0xffcbd5e1);
            line(8.4, 8.8, 1.2, -1.8, 0xffcbd5e1);
        }
        Weapon::Grenade | Weapon::Sticky | Weapon::Stink | Weapon::Mole | Weapon::Pigeon | Weapon::Mine | Weapon::Cooker | Weapon::Bird | Weapon::Triple | Weapon::Dynamite | Weapon::Cat => {
            // na mão, que vai para trás conforme a força
            let back = 7.0 - pull * 13.0;
            let y = match war.weapon {
                Weapon::Dynamite | Weapon::Mine => f.y - 1.0,
                Weapon::Cooker => cy - pull * 4.0,
                Weapon::Cat => f.y,
                _ => cy - 1.0 - pull * 4.0,
            };
            let x = f.x + f.dir * if war.weapon == Weapon::Cat { 11.0 } else { back.max(-6.0) };
            super::shell_at(c, war, war.weapon, (x, y), (f.dir * 30.0, 0.0), 1, side, s);
        }
        Weapon::Shove => {
            // luva de boxe
            line(3.0, 6.0, 2.0, 0.0, 0xffcbd5e1);
            line(7.0, 9.0, 5.4, 0.0, OUTLINE);
            line(7.0, 9.0, 4.0, 0.0, RED);
            line(7.4, 8.2, 1.2, -1.0, 0xffff9d9d);
        }
        Weapon::Fan => {
            line(3.0, 7.0, 2.0, 0.0, 0xff6b7280);
            let (x, y) = (cx + dx * 9.0, cy + dy * 9.0);
            ball(c, x, y, 4.0, OUTLINE, s);
            ball(c, x, y, 3.0, 0xffdbeafe, s);
            let a = war.now as f32 / 60.0;
            for k in 0..3 {
                let b = a + k as f32 * 2.094;
                dot(c, x + b.cos() * 1.8, y + b.sin() * 1.8, 1.8, 0xff4aa8e0, s);
            }
        }
        Weapon::Umbrella if !war.glide => {
            line(-1.0, 3.0, 1.0, 0.0, 0xffcbd5e1);
            line(3.0, 12.0, 3.0, 0.0, OUTLINE);
            line(3.0, 11.0, 2.0, 0.0, RED);
        }
        Weapon::Strike | Weapon::Statue | Weapon::Teleport | Weapon::Undo => {
            // radinho, com a luz piscando
            let x = f.x + f.dir * 7.5;
            dot(c, x, cy - 0.5, 5.0, OUTLINE, s);
            dot(c, x, cy - 0.5, 3.6, 0xff4b5563, s);
            c.fill(px(x + 0.6, s), px(cy - 7.0, s), px(x + 1.6, s), px(cy - 2.0, s), OUTLINE);
            let lamp = match war.weapon {
                Weapon::Teleport => 0xff7dd3fc,
                Weapon::Undo => 0xff4ade80,
                _ => RED,
            };
            dot(c, x, cy - 1.0, 1.4, if (war.now / 250).is_multiple_of(2) { lamp } else { DARK }, s);
        }
        Weapon::Wall => {
            // um tijolo
            let x = f.x + f.dir * 7.5;
            c.fill(px(x - 3.5, s), px(cy - 2.5, s), px(x + 3.5, s), px(cy + 2.5, s), OUTLINE);
            c.fill(px(x - 2.5, s), px(cy - 1.5, s), px(x + 2.5, s), px(cy + 1.5, s), 0xff8b8fa3);
        }
        _ => {}
    }
}
