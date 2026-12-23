//! O Parque, o maior mapa de todos: a boca do palhaço, a roda-gigante, a torre e uma montanha-russa que
//! passa por cima das atrações (sorteadas) e mergulha no chão. Embaixo, o túnel do trem fantasma.

use super::mass::{rough, Brush};
use super::{Dice, Land, Rail, Spot, BACK, BLUE, DARK, GROUND, LAMP, METAL, ORANGE, PANE, PAPER, PINK, PLANKS, PURPLE, RAIL, RED, SAIL, STEEL, TEAL, TENT, TRACK, VINE, WOOD, YELLOW};

/// Cosseno de 0 a 90 graus, de 10 em 10 (nada de seno do sistema: ver `warmap`).
const COS: [f32; 10] = [1.0, 0.984_807_8, 0.939_692_6, 0.866_025_4, 0.766_044_4, 0.642_787_6, 0.5, 0.342_020_1, 0.173_648_2, 0.0];
const WHEEL: i32 = 150;
const LOOP: i32 = 52;
/// O vão com água, no meio do parque.
const GAP: (i32, i32) = (1022, 1098);

/// (cosseno, seno) de `i` × 10 graus.
fn turn(i: i32) -> (f32, f32) {
    let i = i.rem_euclid(36);
    let c = |i: i32| {
        let k = i.rem_euclid(36);
        let k = if k > 18 { 36 - k } else { k };
        if k <= 9 { COS[k as usize] } else { -COS[(18 - k) as usize] }
    };
    (c(i), c(i - 9))
}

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

    /// Risco de enfeite, só onde é ar.
    fn thin(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), t: i32, m: u8) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        (0..=n).for_each(|i| self.back(x0 + (x1 - x0) * i / n - t / 2, y0 + (y1 - y0) * i / n - t / 2, t, t, m));
    }

    /// Escada que sobe de (x, y) andando `dx` por degrau.
    fn stairs(&mut self, x: i32, y: i32, dx: i32, n: i32) {
        for i in 0..n {
            self.rect(if dx > 0 { x + i * dx } else { x + (i + 1) * dx }, y - 4 * (i + 1), dx.abs(), 4, WOOD);
        }
    }

    /// Varal de lâmpadas, com barriga de `drop`.
    fn lights(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), drop: i32) {
        let n = x1 - x0;
        for i in 0..=n {
            let y = y0 + (y1 - y0) * i / n + 4 * drop * i * (n - i) / (n * n);
            self.back(x0 + i, y, 1, 1, VINE);
            if i % 8 == 4 {
                self.back(x0 + i, y + 1, 2, 3, LAMP);
            }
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

type Ride = fn(&mut Pen, i32, i32);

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
    // três das quatro atrações, em qualquer ordem, com o trilho passando por cima
    let mut rides: Vec<(Ride, i32)> = vec![(circus, 158), (haunted, 262), (mirrors, 104), (galleon, 172)];
    let plots = [(852, one), (1268, two), (1706, three)].map(|(x, y)| {
        let (ride, tall) = rides.remove(d.int(0, rides.len() as i32 - 1) as usize);
        (x, y, ride, tall)
    });
    let end_ride = [castle, carousel][d.int(0, 1) as usize];

    tunnels(&mut p, d, [entry, one, two, three, end]);
    gate(&mut p, 146, entry);
    wheel(&mut p, 412, entry);
    tower(&mut p, 2060, end, d.int(380, 430));
    end_ride(&mut p, 2226, end);
    plots.iter().for_each(|&(x, y, ride, _)| ride(&mut p, x, y));
    // a primeira subida é a mais alta: é de lá que o trem ganha embalo
    let mut tops = plots.map(|(_, y, _, tall)| y - tall - d.int(44, 58));
    tops[0] = tops[0].min(tops[1] - 24).min(tops[2] - 24).max(92);
    let low = two.min(three) - 8;
    let (l, r) = (plots[1].0, plots[2].0);
    let knots = [
        (606, entry + 60),
        (634, entry + 14),
        (668, one.min(entry) - 40),
        (742, (one + tops[0]) / 2),
        (806, tops[0]),
        (884, tops[0] + 10),
        (966, (one + tops[0]) / 2 + 20),
        (1052, one.min(two) - 70),
        (1130, (two + tops[1]) / 2 - 8),
        (l - 60, tops[1]),
        (l + 56, tops[1] + 6),
        (1392, (low + tops[1]) / 2 + 20),
        (1444, low - 6),
        (1486, low),
    ];
    let after = [(1486, low), (1528, low - 6), (1580, (low + tops[2]) / 2 + 20), (r - 62, tops[2]), (r + 62, tops[2] + 4), (1838, (three + tops[2]) / 2), (1910, end.min(three) - 36), (1946, end + 14), (1976, end + 60)];
    let mut line = curve(&knots);
    line.extend((1..36).map(|i| turn(i)).map(|(c, s)| (1486.0 + LOOP as f32 * s, low as f32 - LOOP as f32 * (1.0 - c))));
    line.extend(curve(&after));
    coaster(&mut p, &line);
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
    // balões e varais de luz
    let sky = [(652, tops[0] + 20, TEAL), (1052, tops[0] - 24, PINK), (1916, tops[2] - 40, YELLOW)];
    sky.iter().for_each(|&(x, y, m)| balloon(&mut p, x + d.int(-8, 8), (y + d.int(-10, 10)).max(96), m));
    for (from, to, drop) in [((246, entry - 60), (300, entry - 92), 16), ((2076, end - 176), (2160, end - 78), 26), ((1984, end - 78), (2044, end - 176), 26)] {
        p.lights(from, to, drop);
    }
    p.back(1984, end - 78, 2, 78, STEEL);
    for (i, &(x, y)) in [(622, entry), (1112, two), (1960, end), (2312, end)].iter().enumerate() {
        if i == 1 || d.rng.chance(0.7) {
            stand(&mut p, x + if i == 0 { -30 } else { 0 }, y, [RED, TEAL, PINK][i % 3]);
        }
    }
    // camas elásticas a céu aberto
    for (x, y) in [(604, entry), (1530, three), (1984, end), (1016, one)] {
        p.spot(Spot::Spring, x, y - 30);
    }
}

/// Curva que passa por todos os pontos (menos o primeiro e o último, que só dão a direção… e entram também).
fn curve(knots: &[(i32, i32)]) -> Vec<(f32, f32)> {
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

/// O trilho, as colunas, e por onde (e quando) o trem passa.
fn coaster(p: &mut Pen, line: &[(f32, f32)]) {
    // um ponto a cada 2 pixels de trilho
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
    let low = line.iter().filter(|p| (p.0 - 1486.0).abs() < 1.0).map(|p| p.1).fold(0.0, f32::max);
    let ring = |x: f32, y: f32| (x - 1486.0).abs() < LOOP as f32 + 2.0 && y < low - 7.0 && y > low - 2.0 * LOOP as f32 - 4.0;
    for (i, &(x, y)) in dots.iter().enumerate() {
        let (xi, yi) = (x as i32, y as i32);
        // encostado no chão, é só desenho: dá para passar andando
        let bed = (0..24).any(|k| matches!(p.land.mat(p.b.x(xi), yi + k), GROUND | BACK));
        if bed {
            p.back(xi - 2, yi, 5, 4, TRACK);
            p.land.back_only(p.b.left(xi - 2, 5), yi, 5, 4, TRACK);
        } else {
            p.rect(xi - 2, yi, 5, 4, RAIL);
        }
        if i % 24 == 0 && !ring(x, y) {
            // coluna até o chão
            let foot = (yi + 5..p.land.h).find(|&k| matches!(p.land.mat(p.b.x(xi), k), GROUND | BACK)).unwrap_or(yi);
            p.back(xi - 1, yi + 4, 3, foot - yi - 4, STEEL);
            if let Some(&(nx, ny)) = dots.get(i + 24).filter(|n| foot - n.1 as i32 > 60 && foot - yi > 60) {
                p.thin((xi, yi + 50), (nx as i32, ny as i32 + 6), 1, STEEL);
                p.thin((xi, yi + 6), (nx as i32, ny as i32 + 50), 1, STEEL);
            }
        }
    }
    // embalo: quanto mais baixo, mais depressa
    let top = dots.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let mut at = 0.0;
    let ms = dots
        .iter()
        .map(|&(_, y)| {
            at += 2000.0 / (250.0 * 250.0 + 1000.0 * (y - top)).sqrt();
            at as u32
        })
        .collect();
    let dots = dots.iter().map(|&(x, y)| (p.b.x(x as i32), y as i32)).collect();
    p.land.rail = Rail { dots, ms };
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

/// A roda-gigante. Por dentro do aro tem uma escada em zigue-zague.
fn wheel(p: &mut Pen, x: i32, y: i32) {
    let c = y - WHEEL - 24;
    let at = |i: i32, r: i32| {
        let (cos, sin) = turn(i);
        (x + (cos * r as f32) as i32, c + (sin * r as f32) as i32)
    };
    for r in [WHEEL - 2, WHEEL - 20] {
        (0..36).for_each(|i| p.thin(at(i, r), at(i + 1, r), 3, STEEL));
    }
    for i in 0..12 {
        p.thin((x, c), at(i * 3, WHEEL), 2, STEEL);
    }
    for s in [-1, 1] {
        p.thin((x, c), (x + s * 84, y), 6, STEEL);
    }
    for i in 0..36 {
        let (sx, sy) = at(i, WHEEL - if i % 2 == 0 { 27 } else { 44 });
        p.rect(sx - 5, sy, 11, 3, METAL);
        if i % 3 == 1 {
            let (lx, ly) = at(i, WHEEL + 6);
            p.back(lx - 1, ly - 1, 3, 3, LAMP);
        }
    }
    p.oval(x, c, 12, 12, YELLOW);
    p.oval(x, c, 5, 5, RED);
    for k in 0..12 {
        let (cx, cy) = at(k * 3, WHEEL);
        let color = [RED, YELLOW, TEAL, PINK, ORANGE, PURPLE][k as usize % 6];
        // o teto e o chão seguram; no meio, só a janela
        p.rect(cx - 15, cy - 15, 31, 30, 0);
        p.rect(cx - 15, cy - 12, 31, 25, PANE);
        p.rect(cx - 15, cy - 15, 31, 4, color);
        p.rect(cx - 15, cy + 12, 31, 5, color);
        p.rect(cx, cy - 11, 1, 23, STEEL);
    }
    // o degrau de embarque
    p.rect(x - 44, y - 10, 24, 10, WOOD);
    p.rect(x - 40, y - 20, 16, 10, WOOD);
}

/// A torre que despenca: escada por dentro e um mirante lá no alto, com a porta que vem do túnel.
fn tower(p: &mut Pen, x: i32, y: i32, tall: i32) {
    for s in [-15, 12] {
        p.back(x + s, y - tall, 4, tall, STEEL);
    }
    for k in 0..tall / 20 {
        let yy = y - 20 * (k + 1);
        p.thin((x - 13, yy + 20), (x + 13, yy), 1, STEEL);
        if yy > y - tall + 14 {
            p.rect(if k % 2 == 0 { x - 13 } else { x + 2 }, yy, 12, 3, METAL);
        }
    }
    for k in 1..4 {
        let yy = y - tall * k / 4 / 20 * 20;
        let s = if k % 2 == 0 { -46 } else { 16 };
        p.rect(x + s, yy, 30, 4, TEAL);
        p.back(x + s + 14, yy + 4, 2, 3, LAMP);
    }
    let top = y - tall;
    p.rect(x - 34, top, 26, 6, YELLOW);
    p.rect(x + 10, top, 26, 6, YELLOW);
    p.rect(x - 8, top, 6, 6, YELLOW);
    p.rect(x - 34, top - 7, 3, 7, YELLOW);
    p.rect(x + 33, top - 7, 3, 7, YELLOW);
    p.back(x + 1, top - 26, 2, 26, STEEL);
    p.back(x, top - 30, 4, 4, LAMP);
    p.spot(Spot::Portal, x + 22, top - 12);
    p.spot(Spot::Portal, 860, 636);
}

/// O circo: arquibancada, trapézios e o mastro com degraus.
fn circus(p: &mut Pen, x: i32, y: i32) {
    let half = |i: i32| (40 + i * i / 66 + i / 2).min(152);
    for i in 0..92 {
        let (w, yy) = (half(i), y - 156 + i);
        for dx in -w..=w {
            let inside = i > 7 && dx.abs() < half(i - 7) - 4;
            let m = if inside { TENT } else if (dx + 220).rem_euclid(44) < 22 { RED } else { PAPER };
            p.rect(x + dx, yy, 1, 1, m);
        }
    }
    p.back(x - 148, y - 64, 297, 64, TENT);
    for s in [-152, 147] {
        p.rect(x + s, y - 64, 6, 32, RED);
    }
    // a abertura lá em cima, por onde se sai para o telhado
    p.rect(x - 11, y - 156, 22, 9, 0);
    p.back(x - 11, y - 156, 22, 9, TENT);
    p.back(x - 1, y - 186, 3, 186, STEEL);
    for k in 0..7 {
        p.rect(if k % 2 == 0 { x - 13 } else { x + 3 }, y - 20 - 20 * k, 11, 3, WOOD);
    }
    for s in [-1, 1] {
        for k in 0..3 {
            p.rect(x + s * (126 - k * 14) - 9, y - 8 * (3 - k), 18, 8 * (3 - k), [WOOD, BLUE][k as usize % 2]);
        }
        p.rect(x + s * 62 - 16, y - 60 - 14 * s, 32, 4, YELLOW);
        p.thin((x + s * 62 - 14, y - 60 - 14 * s), (x + s * 40, y - 118), 1, VINE);
        p.thin((x + s * 62 + 14, y - 60 - 14 * s), (x + s * 70, y - 100), 1, VINE);
    }
}

/// A casa mal-assombrada: dois andares, sótão e uma torrinha.
fn haunted(p: &mut Pen, x: i32, y: i32) {
    let l = x - 95;
    p.rect(l, y - 140, 190, 140, PURPLE);
    p.rect(l + 6, y - 134, 178, 134, PLANKS);
    p.rect(l + 6, y - 72, 178, 5, WOOD);
    p.rect(l + 132, y - 72, 36, 5, PLANKS);
    p.stairs(l + 60, y, 6, 18);
    p.stairs(l + 128, y - 72, -4, 16);
    p.rect(l + 64, y - 140, 24, 6, PLANKS);
    // portas embaixo e janelas quebradas em cima
    for (dx, up) in [(0, 26), (184, 26), (0, 104), (184, 104)] {
        p.rect(l + dx, y - up, 6, 26, PLANKS);
    }
    for i in 0..60 {
        let half = 110 * i / 60;
        p.rect(x - half, y - 200 + i, 2 * half + 1, 1, DARK);
        if i > 9 {
            p.rect(x - half + 16, y - 200 + i, (2 * half - 31).max(0), 1, PLANKS);
        }
    }
    p.rect(x - 95, y - 140, 24, 6, PURPLE);
    // o buraco no telhado
    p.rect(x - 44, y - 200, 22, 34, 0);
    p.back(x - 44, y - 176, 22, 14, PLANKS);
    p.rect(x - 40, y - 160, 14, 3, WOOD);
    p.window(x - 6, y - 178, 13, 12, LAMP);
    for (dx, up) in [(130, 118), (156, 118), (20, 50), (150, 50)] {
        p.window(l + dx, y - up, 13, 18, LAMP);
    }
    p.rect(x + 62, y - 222, 38, 82, PURPLE);
    p.rect(x + 67, y - 216, 28, 76, PLANKS);
    p.rect(x + 62, y - 172, 5, 26, PLANKS);
    p.rect(x + 95, y - 212, 5, 26, PLANKS);
    p.rect(x + 67, y - 186, 14, 3, WOOD);
    p.rect(x + 82, y - 164, 13, 3, WOOD);
    p.peak(x + 81, y - 262, 27, 40, DARK);
}

/// A sala dos espelhos: paredes que não chegam ao teto nem ao chão.
fn mirrors(p: &mut Pen, x: i32, y: i32) {
    let l = x - 104;
    p.rect(l, y - 74, 208, 74, TEAL);
    p.rect(l + 6, y - 68, 196, 68, PLANKS);
    for (dx, up, tall) in [(0, 30, 30), (202, 30, 30)] {
        p.rect(l + dx, y - up, 6, tall, PLANKS);
    }
    for k in 0..6 {
        let gx = l + 16 + k * 32;
        p.rect(gx, y - 60, 16, 46, STEEL);
        p.rect(gx + 2, y - 58, 12, 42, PANE);
        p.thin((gx + 3, y - 34), (gx + 12, y - 50), 1, SAIL);
        for i in 0..12 {
            p.rect(gx + 2 + i, y - 30 - i, 1, 2, SAIL);
        }
        match k % 3 {
            0 => p.rect(gx + 20, y - 12, 6, 12, TEAL),
            1 => p.rect(gx + 20, y - 68, 6, 32, TEAL),
            _ => p.rect(gx + 17, y - 24, 18, 4, WOOD),
        }
    }
    // letreiro e a claraboia
    p.rect(x - 52, y - 96, 104, 18, YELLOW);
    p.rect(x - 49, y - 93, 98, 12, PURPLE);
    for k in 0..12 {
        p.rect(x - 47 + k * 8, y - 88, 3, 3, LAMP);
    }
    p.rect(x - 40, y - 78, 4, 4, YELLOW);
    p.rect(x + 36, y - 78, 4, 4, YELLOW);
    p.rect(l + 78, y - 74, 24, 6, PLANKS);
    p.rect(l + 58, y - 48, 16, 4, WOOD);
    for (dx, up) in [(-14, 18), (208, 18), (-14, 0), (208, 0)] {
        p.rect(l + dx, y - up, 14, up.min(18), WOOD);
    }
}

/// O barco viking, parado no meio do balanço.
fn galleon(p: &mut Pen, x: i32, y: i32) {
    let top = y - 168;
    for s in [-1, 1] {
        p.thin((x, top), (x + s * 66, y), 6, STEEL);
        p.thin((x, top), (x + s * 40, y - 62), 2, STEEL);
        p.rect(x + s * 92 - 12, y - 14, 24, 14, WOOD);
        p.rect(x + s * 96 - 8, y - 28, 16, 14, WOOD);
    }
    p.oval(x, top, 8, 8, YELLOW);
    for i in -76..=76i32 {
        let rise = i * i / 150;
        p.rect(x + i, y - 42 - rise, 1, 20 + rise / 4, if i.abs() > 70 { YELLOW } else { WOOD });
        if i.rem_euclid(18) < 9 && i.abs() < 66 {
            p.rect(x + i, y - 34 - rise, 1, 6, RED);
        }
    }
    p.oval(x - 80, y - 88, 8, 8, YELLOW);
    p.rect(x - 86, y - 90, 3, 3, DARK);
    for k in 0..6 {
        p.rect(x + if k % 2 == 0 { -14 } else { 3 }, y - 62 - 18 * k, 11, 3, METAL);
    }
}

/// Balão de verdade, amarrado no céu: dá para ficar no cesto e em cima dele.
fn balloon(p: &mut Pen, x: i32, y: i32, m: u8) {
    for dy in -26..=30i32 {
        let half = if dy <= 0 { (((26 * 26 - dy * dy) as f32).sqrt() * 1.05) as i32 } else { 27 - dy * 2 / 3 - dy * dy / 90 };
        for dx in -half..=half {
            // os gomos
            let k = (dx * 5 + half * 5) / (2 * half + 1);
            p.rect(x + dx, y - 34 + dy, 1, 1, if k % 2 == 0 { m } else { PAPER });
        }
    }
    p.thin((x - 7, y - 4), (x - 9, y + 18), 1, VINE);
    p.thin((x + 7, y - 4), (x + 9, y + 18), 1, VINE);
    p.back(x - 1, y - 2, 3, 4, LAMP);
    p.rect(x - 11, y + 18, 23, 4, WOOD);
    p.rect(x - 11, y + 14, 2, 4, WOOD);
    p.rect(x + 10, y + 14, 2, 4, WOOD);
}

/// O castelo inflável: no meio dele, uma cama elástica.
fn castle(p: &mut Pen, x: i32, y: i32) {
    for s in [-1, 1] {
        // o muro, com o portão embaixo
        for k in 0..5 {
            let wx = x + s * (20 + k * 8) - 4;
            p.rect(wx, y - if k % 2 == 0 { 48 } else { 42 }, 8, if k % 2 == 0 { 24 } else { 18 }, if k % 2 == 0 { YELLOW } else { ORANGE });
        }
        p.back(x + s * 36 - 20, y - 24, 40, 24, TENT);
        let t = x + s * 67;
        p.rect(t - 12, y - 72, 25, 46, PINK);
        p.back(t - 12, y - 26, 25, 26, TENT);
        for k in 0..3 {
            p.rect(t - 12 + k * 9, y - 78, 7, 6, PURPLE);
        }
        p.window(t - 4, y - 62, 9, 12, PANE);
        p.back(t, y - 100, 1, 22, STEEL);
        p.back(if s < 0 { t - 12 } else { t + 1 }, y - 100, 12, 7, LAMP);
    }
    p.rect(x - 15, y - 6, 31, 6, PURPLE);
    p.spot(Spot::Spring, x, y - 20);
}

fn carousel(p: &mut Pen, x: i32, y: i32) {
    p.rect(x - 64, y - 8, 129, 8, YELLOW);
    p.rect(x - 70, y - 4, 6, 4, WOOD);
    p.rect(x + 65, y - 4, 6, 4, WOOD);
    p.rect(x - 70, y - 54, 141, 5, PAPER);
    p.peak(x, y - 82, 72, 28, PINK);
    p.oval(x, y - 84, 4, 4, YELLOW);
    p.back(x - 4, y - 49, 9, 41, LAMP);
    for (dx, up, m) in [(-46, 26, PAPER), (-24, 32, ORANGE), (22, 32, TEAL), (44, 26, PAPER)] {
        p.back(x + dx, y - 49, 2, 41, STEEL);
        p.rect(x + dx - 7, y - up, 15, 7, m);
        p.rect(x + dx + 5, y - up - 5, 4, 6, m);
    }
    for k in 0..12 {
        p.back(x - 66 + k * 12, y - 49, 2, 3, LAMP);
    }
}

/// Barraquinha de pipoca, tiro ao alvo ou maçã do amor.
fn stand(p: &mut Pen, x: i32, y: i32, m: u8) {
    p.back(x - 15, y - 34, 31, 34, PLANKS);
    p.rect(x - 15, y - 12, 31, 12, m);
    p.back(x - 15, y - 34, 2, 22, STEEL);
    p.back(x + 14, y - 34, 2, 22, STEEL);
    for k in 0..6 {
        p.rect(x - 18 + k * 6, y - 41, 6, 7, if k % 2 == 0 { m } else { PAPER });
    }
    p.back(x - 9, y - 16, 5, 4, LAMP);
    p.back(x + 2, y - 16, 4, 4, SAIL);
}
