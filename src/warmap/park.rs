//! O Parque, o maior mapa de todos: a boca do palhaço, a roda-gigante, a torre e uma montanha-russa que
//! passa por cima das atrações (sorteadas) e mergulha no chão. Embaixo, o túnel do trem fantasma.

use super::mass::{rough, Brush};
use super::{Dice, Land, Spot, DARK, GROUND, LAMP, METAL, ORANGE, PANE, PAPER, PINK, PLANKS, PURPLE, RED, SAIL, STEEL, TEAL, VINE, WOOD, YELLOW};

/// O vão com água, no meio do parque.
const GAP: (i32, i32) = (1022, 1098);

/// Desenha como se o mapa nunca estivesse espelhado.
struct Pen<'a> {
    land: &'a mut Land,
    b: Brush<'a>,
}

impl Pen<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        self.land.rect(self.b.left(x, w), y, w, h, m);
    }

    /// Só onde é ar.
    fn back(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        self.land.fill_air_only(self.b.left(x, w), y, w, h, m);
    }

    fn oval(&mut self, x: i32, y: i32, rx: i32, ry: i32, m: u8) {
        self.land.oval(self.b.x(x), y, rx, ry, m);
    }

    fn peak(&mut self, x: i32, y: i32, half: i32, h: i32, m: u8) {
        self.land.peak(self.b.x(x), y, half, h, m);
    }

    /// Escada que sobe de (x, y) andando `dx` por degrau.
    fn stairs(&mut self, x: i32, y: i32, dx: i32, n: i32) {
        for i in 0..n {
            self.rect(if dx > 0 { x + i * dx } else { x + (i + 1) * dx }, y - 4 * (i + 1), dx.abs(), 4, WOOD);
        }
    }

    fn window(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        self.rect(x, y, w, h, m);
        self.rect(x + w / 2, y, 1, h, STEEL);
        self.rect(x, y + h / 2, w, 1, STEEL);
    }

    fn floor(&self, x: i32, from: i32) -> Option<i32> {
        self.b.floor(self.land, self.b.x(x), from)
    }

    fn spot(&mut self, kind: Spot, x: i32, from: i32) {
        if let Some(y) = self.floor(x, from) {
            self.land.spots.push((kind, self.b.x(x), y));
        }
    }

    fn burrow(&mut self, dots: &[(i32, i32, i32)]) {
        self.b.burrow(self.land, dots);
    }

    /// Terreno plano na altura `y`, de `a` a `z`.
    fn flat(&mut self, a: i32, z: i32, y: i32) {
        self.rect(a, 0, z - a, y, 0);
        self.rect(a, y, z - a, self.land.h - y, GROUND);
    }
}


pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let h = land.h;
    // a altura do chão em cada canto do parque
    let mut up = || h - d.int(134, 176);
    let (entry, one, two, three, end) = (up(), up(), up(), up(), up());
    let t = |y: i32| h - y;
    b.skyline(land, &[(18, 60), (64, t(entry)), (596, t(entry)), (690, t(one)), (GAP.0, t(one))], true, d);
    b.skyline(land, &[(GAP.1, t(two)), (1420, t(two)), (1546, t(three)), (1870, t(three)), (1990, t(end)), (2330, t(end)), (2382, 60)], true, d);
    let mut p = Pen { land, b };
    for (a, z, y) in [(66, 596, entry), (694, 1010, one), (1110, 1426, two), (1546, 1866, three), (1996, 2326, end)] {
        p.flat(a, z, y);
    }

    tunnels(&mut p, d, [entry, one, two, three, end]);
    gate(&mut p, 146, entry);
    // a ponte de tábuas por cima do vão
    let (a, z) = (GAP.0 - 14, GAP.1 + 14);
    for x in a..z {
        let sag = (x - a) * (z - x) / 190;
        let y = one + (two - one) * (x - a) / (z - a) + sag;
        p.rect(x, y, 1, 4, if x % 9 == 0 { DARK } else { WOOD });
        p.back(x, y - 15 + sag / 4, 1, 1, VINE);
        if x % 18 == 0 {
            p.back(x, y - 15 + sag / 4, 1, 15 - sag / 4, VINE);
        }
    }
}

/// O túnel do trem fantasma antigo, de ponta a ponta, com salas e rampas até o parque.
fn tunnels(p: &mut Pen, d: &mut Dice, [entry, one, two, three, end]: [i32; 5]) {
    let mut deep = || 648 + d.int(-8, 8);
    let y: Vec<i32> = (0..12).map(|_| deep()).collect();
    p.burrow(&[(24, 660, 15), (120, y[0], 18), (300, y[1], 20), (430, y[2] - 6, 34), (560, y[3], 20), (760, y[4], 20), (900, y[5] - 4, 30), (1034, 662, 17)]);
    p.burrow(&[(1086, 662, 17), (1220, y[6] - 4, 30), (1400, y[7], 19), (1560, y[8], 20), (1740, y[9] - 6, 34), (1920, y[10], 20), (2140, y[11] - 4, 30), (2378, 660, 15)]);
    // rampas; a do trem que sai e a do trem que entra são as do meio
    for (x, top, side) in [(224, entry, 1), (612, entry, 1), (1106, two, 1), (1524, three.max(two), -1), (1968, end, -1), (2346, end, -1)] {
        p.burrow(&[(x, top - 4, 14), (x + side * 8, top + 30, 13), (x + side * 34, 622, 13), (x + side * 60, 650, 14)]);
    }
    let _ = one;
    // trilho velho no chão do túnel, escoras e lâmpadas
    for x in (40..2362).step_by(4) {
        if let Some(y) = p.floor(x, 636).filter(|y| *y > 640) {
            p.rect(x, y, 4, 2, if x % 16 < 4 { WOOD } else { METAL });
        }
    }
    for x in (90..2330).step_by(118) {
        if let Some(y) = p.floor(x, 636).filter(|y| *y > 640) {
            let roof = (y - 90..y).rev().find(|&k| p.land.at(p.b.x(x), k)).unwrap_or(y - 40);
            p.rect(x, roof + 1, 2, 5, STEEL);
            p.rect(x - 1, roof + 6, 4, 3, LAMP);
        }
    }
    // o que sobrou do trem de antigamente, e os fantasmas de papelão
    for (x, m) in [(400, RED), (430, PURPLE), (1740, TEAL), (1770, ORANGE), (2140, PINK)] {
        if let Some(y) = p.floor(x, 636) {
            p.rect(x - 12, y - 11, 24, 9, m);
            p.rect(x - 8, y - 14, 5, 3, m);
            p.oval(x - 7, y - 2, 2, 2, DARK);
            p.oval(x + 7, y - 2, 2, 2, DARK);
        }
    }
    for x in [330, 900, 1220, 1660, 2060] {
        if let Some(y) = p.floor(x, 636) {
            for k in 0..22i32 {
                let half = if k < 7 { [3, 5, 6, 7, 7, 8, 8][k as usize] } else { 8 };
                p.land.back_only(p.b.x(x) - half, y - 28 + k, 2 * half + 1, 1, SAIL);
            }
            p.rect(x - 4, y - 23, 3, 4, PANE);
            p.rect(x + 2, y - 23, 3, 4, PANE);
            p.rect(x - 2, y - 16, 5, 3, PANE);
        }
    }
}

/// A entrada: uma cara de palhaço de boca aberta.
fn gate(p: &mut Pen, x: i32, y: i32) {
    let c = y - 90;
    for s in [-1, 1] {
        p.oval(x + s * 74, c - 42, 26, 28, ORANGE);
        p.oval(x + s * 82, c - 12, 17, 17, ORANGE);
    }
    p.oval(x, c, 74, 82, PAPER);
    p.rect(x - 60, y - 40, 121, 40, 0);
    p.rect(x - 90, y - 26, 181, 26, 0);
    p.oval(x, c + 40, 50, 46, 0);
    // por dentro, tábuas escuras
    p.back(x - 58, c - 6, 117, 96, PLANKS);
    for k in 0..6 {
        p.rect(x - 41 + k * 14, c - 2 - [0, 3, 5, 5, 3, 0][k as usize], 12, 9, PAPER);
    }
    for s in [-1, 1] {
        p.oval(x + s * 28, c - 38, 11, 14, DARK);
        p.rect(x + s * 28 - 2, c - 40, 4, 4, RED);
    }
    p.oval(x, c - 18, 11, 11, RED);
    p.peak(x, c - 134, 34, 56, PURPLE);
    p.oval(x, c - 136, 6, 6, YELLOW);
    // sobrancelha para subir da bochecha ao chapéu
    p.rect(x - 98, y - 24, 14, 24, YELLOW);
    p.rect(x + 85, y - 24, 14, 24, YELLOW);
}
