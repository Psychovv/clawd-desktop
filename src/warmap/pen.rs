//! A caneta dos mapas grandes: desenha as construções como se o mapa nunca estivesse espelhado, e traça
//! os caminhos de quem passa por ele.

use super::mass::Brush;
use super::{Land, Spot, GROUND, LAMP, STEEL, VINE, WOOD};

/// Desenha como se o mapa nunca estivesse espelhado.
pub(super) struct Pen<'a> {
    pub(super) land: &'a mut Land,
    pub(super) b: Brush<'a>,
}

impl Pen<'_> {
    pub(super) fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        self.land.rect(self.b.left(x, w), y, w, h, m);
    }

    /// Só onde é ar.
    pub(super) fn back(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        self.land.fill_air_only(self.b.left(x, w), y, w, h, m);
    }

    pub(super) fn oval(&mut self, x: i32, y: i32, rx: i32, ry: i32, m: u8) {
        self.land.oval(self.b.x(x), y, rx, ry, m);
    }

    pub(super) fn peak(&mut self, x: i32, y: i32, half: i32, h: i32, m: u8) {
        self.land.peak(self.b.x(x), y, half, h, m);
    }

    /// Risco de enfeite, só onde é ar.
    pub(super) fn thin(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), t: i32, m: u8) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        (0..=n).for_each(|i| self.back(x0 + (x1 - x0) * i / n - t / 2, y0 + (y1 - y0) * i / n - t / 2, t, t, m));
    }

    /// Escada que sobe de (x, y) andando `dx` por degrau.
    pub(super) fn stairs(&mut self, x: i32, y: i32, dx: i32, n: i32) {
        for i in 0..n {
            self.rect(if dx > 0 { x + i * dx } else { x + (i + 1) * dx }, y - 4 * (i + 1), dx.abs(), 4, WOOD);
        }
    }

    /// Varal de lâmpadas, com barriga de `drop`.
    pub(super) fn lights(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), drop: i32) {
        let n = x1 - x0;
        for i in 0..=n {
            let y = y0 + (y1 - y0) * i / n + 4 * drop * i * (n - i) / (n * n);
            self.back(x0 + i, y, 1, 1, VINE);
            if i % 8 == 4 {
                self.back(x0 + i, y + 1, 2, 3, LAMP);
            }
        }
    }

    pub(super) fn window(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        self.rect(x, y, w, h, m);
        self.rect(x + w / 2, y, 1, h, STEEL);
        self.rect(x, y + h / 2, w, 1, STEEL);
    }

    pub(super) fn floor(&self, x: i32, from: i32) -> Option<i32> {
        self.b.floor(self.land, self.b.x(x), from)
    }

    pub(super) fn spot(&mut self, kind: Spot, x: i32, from: i32) {
        if let Some(y) = self.floor(x, from) {
            self.land.spots.push((kind, self.b.x(x), y));
        }
    }

    pub(super) fn burrow(&mut self, dots: &[(i32, i32, i32)]) {
        self.b.burrow(self.land, dots);
    }

    /// Terreno plano na altura `y`, de `a` a `z`.
    pub(super) fn flat(&mut self, a: i32, z: i32, y: i32) {
        self.rect(a, 0, z - a, y, 0);
        self.rect(a, y, z - a, self.land.h - y, GROUND);
    }
}

/// Curva que passa por todos os pontos (menos o primeiro e o último, que só dão a direção… e entram também).
pub(super) fn curve(knots: &[(i32, i32)]) -> Vec<(f32, f32)> {
    let at = |i: i32| knots[i.clamp(0, knots.len() as i32 - 1) as usize];
    let mut line = Vec::new();
    for i in 0..knots.len() as i32 - 1 {
        let q = [at(i - 1), at(i), at(i + 1), at(i + 2)].map(|p| [p.0 as f32, p.1 as f32]);
        for s in 0..40 {
            let t = s as f32 / 40.0;
            let on = |k: usize| {
                let [a, b, c, e] = [q[0][k], q[1][k], q[2][k], q[3][k]];
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - e) * t * t + (3.0 * b - a - 3.0 * c + e) * t * t * t)
            };
            line.push((on(0), on(1)));
        }
    }
    line.push((at(i32::MAX).0 as f32, at(i32::MAX).1 as f32));
    line
}

/// O mesmo caminho com um ponto a cada 2 pixels.
pub(super) fn even(line: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut dots: Vec<(f32, f32)> = vec![line[0]];
    for &(x, y) in &line[1..] {
        loop {
            let (lx, ly) = dots[dots.len() - 1];
            let far = ((x - lx) * (x - lx) + (y - ly) * (y - ly)).sqrt();
            if far < 2.0 {
                break;
            }
            dots.push((lx + (x - lx) * 2.0 / far, ly + (y - ly) * 2.0 / far));
        }
    }
    dots
}
