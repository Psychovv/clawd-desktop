//! Terreno de uma peça só: chão, ganchos e galerias feitos de traços grossos de beirada irregular.
//!
//! A regra de todo mapa daqui: cada pico tem uma encosta por onde se sobe andando e, do outro lado,
//! um gancho por cima de um abrigo. Quem cai perde tempo, mas acha o caminho de volta.

use super::{solid, Dice, Land, Spot, BACK, BLUE, DARK, GROUND, H, LEAF, METAL, SEA, STONE, VINE, W, WOOD};
use crate::geom::clamp;

/// Um ponto do traço: x, y e o raio ali.
pub(super) type Dot = (i32, i32, i32);

/// O pincel: as irregularidades do mapa inteiro, e se ele pinta espelhado.
#[derive(Clone, Copy)]
pub(super) struct Brush<'a> {
    rough: &'a [f32],
    /// Tamanho do mapa.
    w: i32,
    h: i32,
    flip: bool,
}

pub(super) fn rough(land: &Land, d: &Dice) -> Vec<f32> {
    let w = land.w;
    (0..w * land.h).map(|i| 0.7 * d.grain(i % w, i / w, 26, 40) + 0.3 * d.grain(i % w, i / w, 9, 41)).collect()
}

impl<'a> Brush<'a> {
    pub(super) fn new(land: &Land, rough: &'a [f32], flip: bool) -> Self {
        Brush { rough, w: land.w, h: land.h, flip }
    }

    /// O mesmo pincel, para a outra metade do mapa.
    pub(super) fn other(self) -> Self {
        Brush { flip: !self.flip, ..self }
    }

    /// Quanto a beirada foge ali, de -1 a 1.
    pub(super) fn grain(&self, x: i32, y: i32) -> f32 {
        self.rough[(y * self.w + self.x(x)) as usize]
    }

    pub(super) fn x(&self, x: i32) -> i32 {
        if self.flip { self.w - 1 - x } else { x }
    }

    /// Passa por todos os pontos numa curva; `amp`: quanto a beirada foge do raio.
    pub(super) fn sweep(&self, dots: &[Dot], amp: f32, mut paint: impl FnMut(i32, i32)) {
        let at = |i: usize| dots[i.min(dots.len() - 1)];
        for i in 0..dots.len().max(2) - 1 {
            let q = [at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2)].map(|p| [p.0 as f32, p.1 as f32, p.2 as f32]);
            let long = (q[2][0] - q[1][0]).abs().max((q[2][1] - q[1][1]).abs());
            let n = (long / 3.0) as i32 + 1;
            for s in 0..=n {
                let t = s as f32 / n as f32;
                let on = |k: usize| {
                    let [a, b, c, e] = [q[0][k], q[1][k], q[2][k], q[3][k]];
                    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - e) * t * t + (3.0 * b - a - 3.0 * c + e) * t * t * t)
                };
                let (cx, cy, r) = (on(0), on(1), on(2).max(3.0));
                let far = (r + amp) as i32 + 1;
                for y in (cy as i32 - far).max(0)..=(cy as i32 + far).min(self.h - 1) {
                    for x in (cx as i32 - far).max(0)..=(cx as i32 + far).min(self.w - 1) {
                        let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                        let edge = r + amp * self.rough[(y * self.w + self.x(x)) as usize];
                        if dx * dx + dy * dy <= edge * edge {
                            paint(self.x(x), y);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn fill(&self, land: &mut Land, dots: &[Dot]) {
        self.sweep(dots, 5.0, |x, y| land.set(x, y, GROUND));
    }

    pub(super) fn open(&self, land: &mut Land, dots: &[Dot]) {
        self.sweep(dots, 5.0, |x, y| land.set(x, y, 0));
    }

    /// Galeria por dentro da terra, com o fundo à vista.
    pub(super) fn burrow(&self, land: &mut Land, dots: &[Dot]) {
        self.sweep(dots, 2.0, |x, y| {
            if land.mat(x, y) == GROUND {
                land.set(x, y, BACK);
            }
        });
    }

    /// Morros que passam pelos pontos (x, altura contada de baixo). O primeiro é praia; o último, só se `cut`.
    pub(super) fn skyline(&self, land: &mut Land, knots: &[(i32, i32)], cut: bool, d: &Dice) {
        let (first, last) = (knots[0].0, knots[knots.len() - 1].0);
        for x in first..=last {
            let i = knots.windows(2).position(|k| x <= k[1].0).unwrap_or(0);
            let (a, b) = (knots[i], knots[i + 1]);
            let t = (x - a.0) as f32 / (b.0 - a.0).max(1) as f32;
            let t = t * t * (3.0 - 2.0 * t);
            let tall = a.1 as f32 + (b.1 - a.1) as f32 * t + 5.0 * d.wave(x as f32, 37.0, 50) + 2.0 * d.wave(x as f32, 13.0, 51);
            let shore = clamp((x - first).min(if cut { last - x } else { self.w }) as f32 / 14.0, 0.0, 1.0).sqrt();
            let tall = ((tall * shore) as i32).max(8);
            land.rect(self.x(x), self.h - tall, 1, tall, GROUND);
        }
    }

    /// Passarela de `a` até `b`. Perto de uma encosta ela acaba antes, para quem sobe por baixo passar.
    pub(super) fn beam(&self, land: &mut Land, a: (i32, i32), b: (i32, i32), rope: bool) {
        const HEAD: i32 = 22;
        let n = (b.0 - a.0).abs().max(1);
        let cells: Vec<(i32, i32)> = (0..=n)
            .map(|i| {
                let sag = if rope { 4 * i * (n - i) * (n / 14).min(16) / (n * n) } else { 0 };
                (self.x(a.0 + (b.0 - a.0) * i / n), a.1 + (b.1 - a.1) * i / n + sag)
            })
            .collect();
        let clear = |land: &Land, x: i32, y: i32| (3..HEAD).all(|k| !land.at(x, y + k));
        let ok: Vec<bool> = cells.iter().map(|&(x, y)| !land.at(x, y) && clear(land, x, y)).collect();
        for (i, (&(x, y), ok)) in cells.iter().zip(ok).enumerate() {
            if rope {
                if ok {
                    land.fill_air(x, y, 1, 3, WOOD);
                }
                if i % 12 == 0 {
                    land.fill_air(x, y - 8, 1, 8, VINE);
                }
                land.fill_air(x, y - 8 + i as i32 % 2, 1, 1, VINE);
            } else if ok {
                land.fill_air(x, y, 1, 4, METAL);
                if i % 8 < 2 {
                    land.fill_air(x, y + 1, 1, 2, DARK);
                }
            }
        }
    }

    /// O canto esquerdo, já no mapa, de uma caixa que vai de `x` a `x + w` antes de espelhar.
    pub(super) fn left(&self, x: i32, w: i32) -> i32 {
        self.x(x).min(self.x(x + w - 1))
    }

    /// As duas margens do canal que vai de `a` a `z`: um pouco abaixo de `y` o barranco vira paredão, e quem
    /// cai ali cai direto na água.
    pub(super) fn cliffs(&self, land: &mut Land, a: i32, z: i32, y: i32) {
        for x in [a - 20, z] {
            land.rect(self.left(x, 21), y, 21, land.h - y, 0);
        }
    }

    /// O chão da coluna `x` (já espelhada) de `from` para baixo.
    pub(super) fn floor(&self, land: &Land, x: i32, from: i32) -> Option<i32> {
        (from.max(1)..land.h - SEA - 4).find(|&y| land.at(x, y) && !land.at(x, y - 1))
    }
}

/// Um Clawd de pedra: dos braços se pula para a cabeça.
fn statue(land: &mut Land, x: i32, y: i32) {
    land.rect(x - 15, y - 40, 31, 31, STONE);
    land.rect(x - 23, y - 26, 8, 9, STONE);
    land.rect(x + 16, y - 26, 8, 9, STONE);
    for dx in [-14, -7, 4, 11] {
        land.rect(x + dx, y - 9, 4, 16, STONE);
    }
    land.rect(x - 9, y - 32, 4, 7, DARK);
    land.rect(x + 6, y - 32, 4, 7, DARK);
}

fn palm(land: &mut Land, d: &mut Dice, x: i32, y: i32) {
    let (tall, lean) = (d.int(20, 32), d.int(-5, 5));
    for i in 0..tall {
        land.rect(x + lean * i / tall, y + 2 - i, 3, 1, WOOD);
    }
    let (tx, ty) = (x + lean + 1, y + 2 - tall);
    land.oval(tx, ty, 13, 3, LEAF);
    land.oval(tx - 9, ty + 3, 4, 4, LEAF);
    land.oval(tx + 9, ty + 3, 4, 4, LEAF);
    land.oval(tx, ty - 3, 6, 3, LEAF);
}

fn hut(land: &mut Land, x: i32, y: i32) {
    land.rect(x - 13, y - 15, 26, 18, WOOD);
    land.rect(x - 4, y - 11, 8, 11, 0);
    // (beiral curto, para dar para pular em cima)
    land.peak(x, y - 26, 15, 12, LEAF);
}

/// Metade de uma ilha, da praia de fora (x = 26) até `end`, onde acaba na água ou encontra a outra.
struct Half {
    end: i32,
    /// Altura do chão no meio do vale; `None`: ali é o canal.
    dip: Option<i32>,
    /// Um arco por onde passa o barco.
    arch: bool,
}

impl Half {
    /// Os últimos morros antes do meio.
    fn shore(&self) -> [(i32, i32); 2] {
        match self.dip {
            Some(dip) => [(self.end - 44, dip), (self.end, dip)],
            None => [(self.end - 26, 50), (self.end, 34)],
        }
    }
}

/// Pico com o gancho virado para o meio. Devolve de onde sai a ponte.
fn hook(land: &mut Land, d: &mut Dice, b: Brush, h: &Half) -> i32 {
    let (p, t) = (h.end - d.int(134, 170), d.int(82, 112));
    let [k, l] = h.shore();
    b.skyline(land, &[(26, 62), (76, d.int(84, 100)), (p - 118, 112), (p - 34, H - t - 12), (p, H - t - 4), (p + 26, 150), k, l], h.dip.is_none(), d);
    let tip = p + d.int(84, 106);
    b.fill(land, &[(p - 6, t + 34, 30), (p + 36, t + 24, 23), (tip, t + 27, 14)]);
    let low = h.dip.unwrap_or(76);
    b.open(land, &[(p + 78, H - low - 28, 22), (p + 50, H - low - 28, 20), (p + 36, H - low - 24, 12)]);
    b.burrow(land, &[(p + 44, H - low - 18, 12), (p - 30, H - d.int(74, 92), 12), (112, H - 88, 12), (62, H - 102, 13)]);
    tip - 4
}

/// Chapada larga: por fora se sobe andando, por dentro é um paredão com a beirada para fora.
fn mesa(land: &mut Land, d: &mut Dice, b: Brush, h: &Half) -> i32 {
    let t = d.int(140, 168);
    let e = h.end - d.int(44, 70);
    let [k, l] = h.shore();
    let tall = H - t;
    b.skyline(land, &[(26, 64), (84, 92), (160, tall - 16), (216, tall + d.int(-14, 34)), (e - 56, tall), (e - 14, tall - 26), (e + 2, 92), (k.0.max(e + 6), k.1), l], h.dip.is_none(), d);
    b.fill(land, &[(e - 60, t + 26, 24), (e - 24, t + 20, 16), (e + 16, t + 17, 10)]);
    let low = h.dip.unwrap_or(76);
    let mid = d.int(196, 226);
    if h.arch {
        b.open(land, &[(mid - 8, H, 46), (mid, H - 46, 40), (mid + 8, H, 46)]);
        b.burrow(land, &[(e + 8, H - low - 16, 12), (e - 40, H - low + 6, 12), (mid + 40, H - 32, 13)]);
        b.burrow(land, &[(mid - 38, H - 32, 13), (mid - 84, H - 62, 12), (66, H - 100, 13)]);
    } else {
        // um salão por dentro
        b.burrow(land, &[(e + 8, H - low - 16, 12), (e - 40, H - 88, 14), (mid + 30, H - 98, 26), (mid - 20, H - 98, 24), (120, H - 92, 13), (62, H - 100, 13)]);
    }
    e + 12
}

/// Morro que desce comprido para o meio, com o gancho para fora, por cima da praia.
fn wave(land: &mut Land, d: &mut Dice, b: Brush, h: &Half) -> i32 {
    let (p, t) = (d.int(186, 214), d.int(92, 124));
    let [k, l] = h.shore();
    let foot = h.end - d.int(74, 96);
    b.skyline(land, &[(26, 56), (90, 70), (p - 40, 96), (p + 2, H - t - 6), (p + 52, H - t - 30), (foot, 122), k, l], h.dip.is_none(), d);
    b.fill(land, &[(p + 10, t + 36, 30), (p - 30, t + 24, 23), (p - d.int(80, 104), t + 27, 14)]);
    b.open(land, &[(70, H - 98, 22), (p - 60, H - 104, 22), (p - 44, H - 100, 14)]);
    b.burrow(land, &[(p - 50, H - 92, 12), (p + 30, H - 82, 12), (foot - 30, H - 104, 13), (foot + 26, H - 122, 13)]);
    p + 70
}

pub fn isles(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let channel = d.rng.chance(0.5);
    let mid = 480 + d.int(-34, 34);
    let dip = (!channel).then(|| d.int(78, 98));
    let half = if channel { 47 } else { 0 };
    // sem canal no meio, o barco passa por baixo da chapada
    let first = if channel { d.int(0, 2) } else { 1 };
    let second = if first == 1 { [0, 2][d.int(0, 1) as usize] } else { d.int(0, 2) };
    let mut ends = Vec::new();
    for (kind, b, end, arch) in [(first, b, mid - half, !channel), (second, b.other(), W - 1 - mid - half, false)] {
        let h = Half { end, dip, arch };
        let x = [hook, mesa, wave][kind as usize](land, d, b, &h);
        ends.push(b.x(x));
    }
    ends.sort();
    let whole = Brush::new(land, &rough, false);
    if let [Some(l), Some(r)] = [ends[0], ends[1]].map(|x| whole.floor(land, x, 40).map(|y| (x, y))) {
        whole.beam(land, l, r, true);
    }
    let boat = if channel { b.x(mid) } else { arch_at(land) };
    land.spots.push((Spot::Boat, boat, H - SEA));
    furnish(land, d);
}

/// O meio do maior pedaço de água.
fn arch_at(land: &Land) -> i32 {
    let mut best = (0, W / 2);
    let mut from = 30;
    for x in 30..W - 28 {
        if land.at(x, H - SEA) || x == W - 29 {
            best = best.max((x - from, (x + from) / 2));
            from = x + 1;
        }
    }
    best.1
}

/// Coqueiros, a cabana e a estátua, em cima da ilha.
fn furnish(land: &mut Land, d: &mut Dice) {
    // (longe da boca das tocas)
    let earth = |land: &Land, x: i32, y: i32| (0..14).all(|k| land.mat(x, y + k) == GROUND);
    let near_hole = |land: &Land, x: i32, y: i32| (-24..=24).step_by(4).any(|dx| (-24..=16).step_by(4).any(|dy| land.mat(x + dx, y + dy) == BACK));
    let ground = |land: &Land, x: i32| land.top(x).filter(|&y| y > 60 && y < H - 40 && earth(land, x, y) && !near_hole(land, x, y));
    // os lugares mais planos para as coisas grandes
    let mut flat: Vec<(i32, i32, i32)> = (44..W - 44)
        .step_by(4)
        .filter_map(|x| {
            let feet: Vec<i32> = (-3..=3).filter_map(|k| ground(land, x + k * 6)).collect();
            let (high, low) = (feet.iter().min()?, feet.iter().max()?);
            (feet.len() == 7 && low - high < 12).then_some((low - high, x, *low))
        })
        .collect();
    flat.sort();
    flat.truncate(26);
    let mut used: Vec<i32> = Vec::new();
    for big in [true, false] {
        flat.retain(|f| used.iter().all(|u| (u - f.1).abs() > 90));
        if flat.is_empty() {
            break;
        }
        let (_, x, y) = flat[d.int(0, flat.len() as i32 - 1) as usize];
        if big { statue(land, x, y) } else { hut(land, x, y) }
        used.push(x);
    }
    for i in 0..9 {
        let x = 60 + i * 102 + d.int(-26, 26);
        if used.iter().any(|u| (u - x).abs() < 40) {
            continue;
        }
        let feet: Vec<i32> = [0, -8, 8].iter().filter_map(|k| ground(land, x + k)).collect();
        if let [y, a, b] = feet[..] {
            if (a - b).abs() > 9 {
                continue; // na ladeira o tronco taparia a subida
            }
            palm(land, d, x, y);
            used.push(x);
        }
    }
}

pub fn cave(land: &mut Land, d: &mut Dice) {
    land.rect(0, 0, W, H, GROUND);
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let wings: [fn(&mut Land, &mut Dice, Brush); 4] = [ring, slope, snake, terrace];
    let (l, r) = (d.int(0, 3), d.int(1, 3));
    wings[l as usize](land, d, b);
    wings[((l + r) % 4) as usize](land, d, b.other());
    [heart, mound, well][d.int(0, 2) as usize](land, d, b);
    // estalactites soltas (caem) e cristais cravados no teto
    for i in 0..10 {
        let x = 56 + i * 94 + d.int(-20, 20);
        let Some(y) = (24..200).find(|&y| land.at(x, y - 1) && (y..y + 40).all(|yy| !land.at(x, yy))) else { continue };
        if i % 2 == 0 {
            land.spots.push((Spot::Spike, x, y));
            continue;
        }
        let long = d.int(7, 15);
        for k in 0..long {
            let half = (15 - k) / 5;
            land.rect(x - half, y + k - 2, 2 * half + 1, 1, BLUE);
        }
    }
}

// As alas da caverna vão da ponta (x = 40) até x = 400, onde encontram o miolo em dois lugares: no
// meio, na altura 176, e embaixo, na altura 284.

/// Dois bolsões, um em cima do outro, que se encontram na ponta; no meio, um buraco com passarela.
fn ring(land: &mut Land, d: &mut Dice, b: Brush) {
    let (y, z) = (d.int(86, 112), d.int(258, 278));
    b.open(land, &[(80, y + 10, 28), (d.int(140, 180), y - 4, d.int(34, 46)), (258, y + 8, 34), (322, 140, 25), (400, 176, 24)]);
    b.open(land, &[(72, z - 24, 26), (d.int(140, 180), z, d.int(30, 40)), (270, z + 6, 30), (400, 284, 23)]);
    b.burrow(land, &[(78, z - 20, 19), (46, 186, 16), (54, 150, 16), (88, y + 18, 19)]);
    let hole = d.int(172, 226);
    b.open(land, &[(hole, y + 24, 20), (hole + 5, z - 30, 22)]);
    across(land, b, hole, y + 10);
    lake(land, d, b, 300);
    props(land, d, b, &[(100, y), (230, z - 20)]);
}

/// Uma sala alta com uma rampa grossa, e um esconderijo embaixo dela.
fn slope(land: &mut Land, d: &mut Dice, b: Brush) {
    let y = d.int(96, 118);
    b.open(land, &[(86, y, 34), (170, y + 14, 50), (260, 160, 62), (330, 180, 44), (400, 176, 28)]);
    b.open(land, &[(76, 250, 30), (150, 262, 36), (240, 250, 46), (330, 256, 40), (400, 284, 24)]);
    b.open(land, &[(200, 200, 40), (300, 210, 50)]);
    // a rampa sai da parede da ponta e desce até o chão
    b.fill(land, &[(24, y + 60, 20), (96, y + 56, 15), (176, y + 74, 14), (250, 236, 14), (322, 300, 20)]);
    b.open(land, &[(150, 272, 24), (96, 262, 22)]);
    b.open(land, &[(110, 282, 14), (220, 308, 13), (340, 292, 16), (400, 284, 22)]);
    crystal(land, d, b, 96, y + 10);
    props(land, d, b, &[(150, 250)]);
}

/// Uma galeria só, que vai e volta em três andares.
fn snake(land: &mut Land, d: &mut Dice, b: Brush) {
    let j = d.int(-8, 8);
    b.open(land, &[(400, 176, 25), (320, 184 + j, 25), (210, 182 + j, 28), (116, 176, 23)]);
    b.open(land, &[(112, 82, 25), (210, 74 + j, d.int(28, 36)), (300, 84, 32), (340, 92, 20)]);
    b.open(land, &[(110, 280, 26), (220, 282 + j / 2, d.int(28, 34)), (320, 280, 26), (400, 284, 23)]);
    b.burrow(land, &[(122, 178, 18), (72, 150, 17), (70, 112, 17), (118, 84, 18)]);
    b.burrow(land, &[(122, 182, 17), (72, 208, 17), (62, 246, 17), (116, 282, 20)]);
    // atalho: um buraco no andar de cima, com passarela
    let hole = d.int(262, 296);
    b.open(land, &[(hole, 104, 17), (hole, 160, 18)]);
    across(land, b, hole, 94);
    lake(land, d, b, 180);
    crystal(land, d, b, 236, 50);
    props(land, d, b, &[(170, 156), (280, 256)]);
}

/// Degraus grandes que sobem até a ponta, com uma galeria por dentro deles.
fn terrace(land: &mut Land, d: &mut Dice, b: Brush) {
    let steps = [(400, 296), (352, 274), (304, 250), (250, 226), (200, 202), (146, 176), (92, 152), (36, 152)];
    let j = d.int(-6, 6);
    for w in steps.windows(2) {
        let (x0, x1, floor) = (w[1].0, w[0].0, w[1].1 + j);
        let tall = 62 + d.int(0, 22);
        b.open(land, &[((x0 + 6).max(62), floor - tall / 2, tall / 2), (x1 + 4, floor - tall / 2, tall / 2)]);
        land.rect(b.x(x0).min(b.x(x1)), floor, x1 - x0 + 1, 30, GROUND);
    }
    b.open(land, &[(330, 200, 40), (400, 180, 30)]);
    b.open(land, &[(372, 276, 20), (404, 284, 23)]);
    b.burrow(land, &[(356, 296, 14), (280, 306, 14), (180, 290, 22), (110, 268, 24), (64, 230, 16), (56, 186, 14), (62, 140, 14)]);
    crystal(land, d, b, 170, 110);
    props(land, d, b, &[(76, 90), (225, 150)]);
}

/// O miolo: uma sala no meio, com descida dos dois lados.
fn heart(land: &mut Land, d: &mut Dice, b: Brush) {
    let y = d.int(150, 172);
    b.open(land, &[(396, 176, 25), (440, y + 6, 40), (490, y - 6, d.int(48, 62)), (530, y + 8, 38), (566, 176, 25)]);
    b.open(land, &[(396, 284, 23), (420, 250, 22), (450, y + 40, 22)]);
    b.open(land, &[(566, 284, 23), (540, 250, 22), (512, y + 40, 22)]);
    b.burrow(land, &[(410, 290, 15), (480, 302, 15), (550, 290, 15)]);
    crystal(land, d, b, 480, y);
}

/// Um salão até quase o teto, com um monte no meio e passarelas para os lados.
fn mound(land: &mut Land, d: &mut Dice, b: Brush) {
    let top = d.int(150, 176);
    b.open(land, &[(396, 178, 28), (430, 160, 60), (480, 134, 86), (530, 160, 60), (566, 178, 28)]);
    b.open(land, &[(396, 284, 23), (430, 240, 34), (530, 240, 34), (566, 284, 23)]);
    b.fill(land, &[(436, 296, 34), (464, 232, 24), (480, top + 18, 15)]);
    b.fill(land, &[(524, 296, 34), (496, 232, 24), (480, top + 18, 15)]);
    b.burrow(land, &[(410, 292, 14), (480, 306, 14), (550, 292, 14)]);
}

/// Um poço que vai do teto à água, com passarelas que não fecham.
fn well(land: &mut Land, d: &mut Dice, b: Brush) {
    let x = 480 + d.int(-14, 14);
    b.open(land, &[(396, 176, 25), (440, 150, 32), (x, 110, 48), (520, 150, 32), (566, 176, 25)]);
    b.open(land, &[(x, 110, 44), (x + 4, 220, 40), (x, H, 44)]);
    b.open(land, &[(396, 284, 22), (x, 284, 30), (566, 284, 22)]);
    // (antes das passarelas, para não sobrar lasca presa nelas)
    tidy(land);
    for (y, long) in [(196, 34), (304, 58)] {
        for (b, x) in [(b, x), (b.other(), W - 1 - x)] {
            let Some(l) = (30..90).map(|k| x - k).find(|&xx| land.at(b.x(xx), y)) else { continue };
            b.beam(land, (l + 1, y), (l + long, y), false);
        }
    }
}

/// Passarela por cima do buraco que passa pela coluna `x`, na altura do chão em volta.
fn across(land: &mut Land, b: Brush, x: i32, from: i32) {
    let side = |land: &Land, dir: i32| {
        (12..60).map(|k| x + dir * k).find_map(|xx| b.floor(land, b.x(xx), from).filter(|y| *y < from + 46).map(|y| (xx, y)))
    };
    let (Some(l), Some(r)) = (side(land, -1), side(land, 1)) else { return };
    // só metade: pela outra se cai, e se volta
    let half = ((l.0 + r.0) / 2 - 2, (l.1 + r.1) / 2);
    b.beam(land, l, half, false);
}

/// Água no fundo da galeria de baixo, perto da coluna `x`.
fn lake(land: &mut Land, d: &mut Dice, b: Brush, x: i32) {
    let x = x + d.int(-24, 24);
    let r = d.int(17, 23);
    b.open(land, &[(x, 290, r), (x, H, r + 6)]);
}

/// Cristais gigantes no chão: cobertura, e dá para pular em cima.
fn crystal(land: &mut Land, d: &mut Dice, b: Brush, x: i32, from: i32) {
    let x = b.x(x + d.int(-10, 10));
    for (dx, tall, half) in [(-9, 15, 5), (8, 12, 5), (0, 25, 6)] {
        let Some(y) = b.floor(land, x + dx, from) else { continue };
        for k in 0..tall + 5 {
            let w = (k + 1).min(half);
            land.fill_air(x + dx - w, y - tall + k, 2 * w, 1, if dx < 0 { METAL } else { BLUE });
        }
    }
}

/// Escoras de mina.
fn props(land: &mut Land, d: &mut Dice, b: Brush, at: &[(i32, i32)]) {
    for &(x, from) in at {
        let x = b.x(x + d.int(-14, 14));
        let feet: Vec<i32> = [-13, 0, 12].iter().filter_map(|k| b.floor(land, x + k, from)).collect();
        let (Some(&high), Some(&low)) = (feet.iter().min(), feet.iter().max()) else { continue };
        if feet.len() < 3 || low - high > 12 {
            continue;
        }
        land.fill_air(x - 16, high - 28, 32, 4, WOOD);
        for dx in [-14, 11] {
            land.fill_air(x + dx, high - 24, 3, low - high + 28, WOOD);
        }
    }
}

/// O barro que não está preso a nada: pedacinhos que sobraram do pincel viram ar.
pub fn tidy(land: &mut Land) {
    let (w, h) = (land.w, land.h);
    let mut seen = vec![false; (w * h) as usize];
    for i in 0..w * h {
        let mut todo = vec![i];
        let mut all = Vec::new();
        while let Some(k) = todo.pop() {
            let (x, y) = (k % w, k / w);
            if solid(land.mat(x, y)) && !std::mem::replace(&mut seen[k as usize], true) {
                all.push(k);
                let near = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                todo.extend(near.iter().filter(|n| (0..w).contains(&n.0) && (0..h).contains(&n.1)).map(|n| n.1 * w + n.0));
            }
        }
        if all.len() < 1800 && all.iter().all(|k| land.mat(k % w, k / w) == GROUND) {
            all.iter().for_each(|k| land.set(k % w, k / w, 0));
        }
    }
}
