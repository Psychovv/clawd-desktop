//! Os mapas da Guerra de Clawds: o terreno de cada tema (ilhas, caverna, neve, deserto, lua, queijo,
//! escritório e vulcão), sorteado pela semente.
//!
//! Só contas simples (nada de seno do sistema): os dois PCs de uma guerra pela rede geram o mesmo
//! terreno, pixel por pixel, a partir da mesma semente.

use crate::geom::clamp;
use crate::rng::Rng;

/// Tamanho de todo mapa, em pixels do sprite (a janela mostra só um pedaço).
pub const W: i32 = 960;
pub const H: i32 = 360;

/// Tamanho da parede que se põe no jogo.
pub const WALL_W: i32 = 8;
pub const WALL_H: i32 = 28;

/// Do que é feito cada pixel. `GROUND` tem a cor do tema; o resto é igual em todo mapa.
pub const GROUND: u8 = 1;
pub const WOOD: u8 = 2;
pub const LEAF: u8 = 3;
pub const STONE: u8 = 4;
pub const METAL: u8 = 5;
pub const PAPER: u8 = 6;
pub const DARK: u8 = 7;
pub const RED: u8 = 8;
pub const BLUE: u8 = 9;
pub const DESK: u8 = 10;
/// Cor de cada material (posição = número; os dois primeiros não usam).
pub const COLORS: [u32; 11] =
    [0, 0, 0xff8b5e3c, 0xff3f9b4b, 0xff8b8fa3, 0xffb6bfcc, 0xfff1f0ea, 0xff2b2f3a, 0xffd9534f, 0xff4aa8e0, 0xffc79a63];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Map {
    Isles,
    Cave,
    Snow,
    Desert,
    Moon,
    Cheese,
    Office,
    Volcano,
}

pub const MAPS: [Map; 8] = [Map::Isles, Map::Cave, Map::Snow, Map::Desert, Map::Moon, Map::Cheese, Map::Office, Map::Volcano];

impl Map {
    pub fn name(self) -> &'static str {
        match self {
            Map::Isles => "Ilhas",
            Map::Cave => "Caverna",
            Map::Snow => "Neve",
            Map::Desert => "Deserto",
            Map::Moon => "Lua",
            Map::Cheese => "Queijo",
            Map::Office => "Escritório",
            Map::Volcano => "Vulcão",
        }
    }

    /// Número na rede e no config.
    pub fn code(self) -> u8 {
        MAPS.iter().position(|m| *m == self).unwrap_or(0) as u8
    }

    pub fn from_code(n: u64) -> Option<Map> {
        MAPS.get(usize::try_from(n).ok()?).copied()
    }

    /// Quanto da gravidade normal.
    pub fn gravity(self) -> f32 {
        if self == Map::Moon { 0.5 } else { 1.0 }
    }

    /// Quanto o vento empurra (na lua não venta; na caverna, quase nada).
    pub fn wind(self) -> f32 {
        match self {
            Map::Moon => 0.0,
            Map::Cave | Map::Office => 0.35,
            Map::Desert => 1.35,
            _ => 1.0,
        }
    }

    /// Quem cai rolando escorrega longe.
    pub fn ice(self) -> bool {
        self == Map::Snow
    }

    /// Tem teto: nada cai do céu.
    pub fn roofed(self) -> bool {
        self == Map::Cave
    }

    /// Turno em que o mar (ou a lava, ou o café) começa a subir.
    pub fn tide_turn(self) -> u32 {
        if self == Map::Volcano { 10 } else { 16 }
    }

    pub fn tide_line(self) -> &'static str {
        match self {
            Map::Volcano => "A lava está subindo!",
            Map::Office => "O café está subindo!",
            Map::Moon => "O vazio está subindo!",
            Map::Desert => "A areia movediça está subindo!",
            Map::Cheese => "O molho está subindo!",
            _ => "A maré está subindo!",
        }
    }
}

/// O chão, pixel por pixel do sprite: 0 é ar, o resto é o material.
#[derive(Clone, PartialEq)]
pub struct Land {
    pub w: i32,
    pub h: i32,
    cells: Vec<u8>,
}

impl Land {
    pub fn empty(w: i32, h: i32) -> Land {
        Land { w, h, cells: vec![0; (w * h) as usize] }
    }

    pub fn mat(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    pub fn at(&self, x: i32, y: i32) -> bool {
        self.mat(x, y) != 0
    }

    pub fn set(&mut self, x: i32, y: i32, m: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize] = m;
        }
    }

    pub fn carve(&mut self, cx: f32, cy: f32, r: f32) {
        for y in (cy - r) as i32..=(cy + r) as i32 {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                if (x as f32 - cx).hypot(y as f32 - cy) <= r {
                    self.set(x, y, 0);
                }
            }
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, m);
            }
        }
    }

    /// Parede com o meio em (cx, cy), só onde é ar.
    pub fn wall(&mut self, cx: f32, cy: f32) {
        let (x0, y0) = (cx as i32 - WALL_W / 2, cy as i32 - WALL_H / 2);
        for y in y0..y0 + WALL_H {
            for x in x0..x0 + WALL_W {
                if !self.at(x, y) {
                    self.set(x, y, STONE);
                }
            }
        }
    }

    /// Elipse cheia.
    fn oval(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, m: u8) {
        for y in -ry..=ry {
            for x in -rx..=rx {
                if x * x * ry * ry + y * y * rx * rx <= rx * rx * ry * ry {
                    self.set(cx + x, cy + y, m);
                }
            }
        }
    }

    /// Triângulo em pé, com a ponta em (cx, y) e `h` de altura.
    fn peak(&mut self, cx: i32, y: i32, half: i32, h: i32, m: u8) {
        for i in 0..h {
            let k = half * i / h.max(1);
            self.rect(cx - k, y + i, 2 * k + 1, 1, m);
        }
    }

    /// Ilha voando: reta em cima e redonda embaixo.
    fn isle(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, m: u8) {
        for y in 0..ry {
            let k = 1.0 - (y as f32 / ry as f32) * (y as f32 / ry as f32);
            let half = (rx as f32 * k.sqrt()) as i32;
            self.rect(cx - half, cy + y, 2 * half + 1, 1, m);
        }
    }

    /// A superfície na coluna `x` (o primeiro chão de cima para baixo).
    fn top(&self, x: i32) -> Option<i32> {
        (0..self.h).find(|&y| self.at(x, y))
    }
}

/// Sorteios da geração: números fixos pela semente.
struct Dice {
    rng: Rng,
    salt: u32,
}

impl Dice {
    /// Inteiro em [a, b].
    fn int(&mut self, a: i32, b: i32) -> i32 {
        a + (self.rng.next() * (b - a + 1) as f32) as i32
    }

    /// Onda suave (-1..1) que muda a cada `period` pixels.
    fn wave(&self, x: f32, period: f32, k: u32) -> f32 {
        let hash = |i: i32| {
            let mut h = (i as u32).wrapping_mul(0x9e37_79b1) ^ self.salt.wrapping_add(k.wrapping_mul(0x85eb_ca6b));
            h ^= h >> 15;
            h = h.wrapping_mul(0x2c1b_3c6d);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297a_2d39);
            ((h ^ (h >> 15)) & 0xffff) as f32 / 32767.5 - 1.0
        };
        let p = x / period;
        let i = p.floor();
        let t = p - i;
        let t = t * t * (3.0 - 2.0 * t);
        hash(i as i32) * (1.0 - t) + hash(i as i32 + 1) * t
    }
}

/// O terreno do mapa.
pub fn generate(map: Map, seed: u64) -> Land {
    let mut land = Land::empty(W, H);
    let mut d = Dice { rng: Rng::new(seed ^ 0x3a9_u64.wrapping_mul(map.code() as u64 + 1)), salt: seed as u32 ^ (seed >> 32) as u32 };
    match map {
        Map::Isles => isles(&mut land, &mut d),
        Map::Cave => cave(&mut land, &mut d),
        Map::Snow => snow(&mut land, &mut d),
        Map::Desert => desert(&mut land, &mut d),
        Map::Moon => moon(&mut land, &mut d),
        Map::Cheese => cheese(&mut land, &mut d),
        Map::Office => office(&mut land, &mut d),
        Map::Volcano => volcano(&mut land, &mut d),
    }
    land
}

/// Morros com `gaps` canais de água; `tall(x)`: altura em pixels.
fn hills(land: &mut Land, d: &mut Dice, gaps: i32, tall: impl Fn(&Dice, f32) -> f32) -> Vec<i32> {
    let step = W / (gaps + 1);
    let cuts: Vec<i32> = (1..=gaps).map(|i| step * i + d.int(-step / 5, step / 5)).collect();
    for x in 0..W {
        let shore = cuts.iter().map(|g| (x - g).abs() - 11).min().unwrap_or(W).min(x - 24).min(W - 24 - x);
        if shore <= 0 {
            continue;
        }
        // a beirada é arredondada
        let t = tall(d, x as f32) * clamp(shore as f32 / 16.0, 0.0, 1.0).sqrt();
        let top = H - (t as i32).max(16);
        land.rect(x, top, 1, H - top, GROUND);
    }
    cuts
}

fn floating(land: &mut Land, d: &mut Dice, n: i32, (y0, y1): (i32, i32), m: u8) {
    for i in 0..n {
        let cx = W * (2 * i + 1) / (2 * n) + d.int(-30, 30);
        let (cy, rx, ry) = (d.int(y0, y1), d.int(24, 46), d.int(9, 16));
        land.isle(cx, cy, rx, ry, m);
    }
}

/// Lugares espalhados onde tem superfície: (x, y do chão).
fn spots(land: &Land, d: &mut Dice, n: i32) -> Vec<(i32, i32)> {
    (0..n)
        .filter_map(|i| {
            let x = 40 + (W - 80) * i / n + d.int(4, (W - 80) / n - 4);
            land.top(x).map(|y| (x, y))
        })
        .filter(|&(_, y)| y > 70 && y < H - 24)
        .collect()
}

/// Um lugar largo no chão de baixo, para as coisas grandes.
fn wide_spot(land: &Land, d: &mut Dice, half: i32) -> Option<(i32, i32)> {
    let low = |x: i32| (196..H - 24).find(|&y| land.at(x, y) && !land.at(x, y - 1));
    (0..60).find_map(|_| {
        let x = d.int(60 + half, W - 60 - half);
        let (a, m, b) = (low(x - half)?, low(x)?, low(x + half)?);
        ((a - m).abs() < 14 && (b - m).abs() < 14).then_some((x, a.max(m).max(b)))
    })
}

/// Ponte de madeira de um lado ao outro de cada canal.
fn bridge(land: &mut Land, cut: i32) {
    let (Some(a), Some(b)) = (land.top(cut - 24), land.top(cut + 24)) else { return };
    for x in cut - 24..=cut + 24 {
        let y = a + (b - a) * (x - cut + 24) / 48;
        land.rect(x, y, 1, 4, WOOD);
    }
}

fn isles(land: &mut Land, d: &mut Dice) {
    let cuts = hills(land, d, 3, |d, x| 108.0 + 46.0 * d.wave(x, 95.0, 1) + 16.0 * d.wave(x, 31.0, 2));
    let pick = d.int(0, 2) as usize;
    bridge(land, cuts[pick]);
    floating(land, d, 6, (96, 168), GROUND);
    for (i, (x, y)) in spots(land, d, 7).into_iter().enumerate() {
        if i == 3 {
            // cabana
            land.rect(x - 13, y - 15, 26, 18, WOOD);
            land.rect(x - 4, y - 11, 8, 11, 0);
            land.peak(x, y - 26, 18, 12, LEAF);
            continue;
        }
        // coqueiro meio torto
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
}

fn cave(land: &mut Land, d: &mut Dice) {
    land.rect(0, 0, W, H, GROUND);
    // dois andares de galerias, ligados por poços
    for x in 14..W - 14 {
        let xf = x as f32;
        let roof = 44.0 + 16.0 * d.wave(xf, 70.0, 1) + 9.0 * d.wave(xf, 17.0, 2);
        let mid = 158.0 + 20.0 * d.wave(xf, 110.0, 3) + 5.0 * d.wave(xf, 23.0, 4);
        let low = 196.0 + 18.0 * d.wave(xf, 120.0, 5) + 9.0 * d.wave(xf, 19.0, 6);
        let floor = 300.0 + 24.0 * d.wave(xf, 100.0, 7) + 5.0 * d.wave(xf, 29.0, 8);
        land.rect(x, roof as i32, 1, (mid - roof) as i32, 0);
        land.rect(x, low as i32, 1, (floor - low) as i32, 0);
    }
    for i in 0..4 {
        let x = W * (2 * i + 1) / 8 + d.int(-50, 50);
        let half = d.int(17, 26);
        land.rect(x - half, 130, 2 * half, 100, 0);
        // um degrau no meio do poço
        land.rect(x - 9, 190 + d.int(-8, 8), 18, 5, WOOD);
    }
    // lagos no fundo
    for i in 0..3 {
        let x = W * (2 * i + 1) / 6 + d.int(-60, 60);
        land.isle(x, 270, d.int(26, 40), 100, 0);
    }
    // cristais no teto e escoras de mina
    for i in 0..9 {
        let x = 60 + i * 100 + d.int(-20, 20);
        if let Some(y) = (30..120).find(|&y| land.at(x, y - 1) && !land.at(x, y)) {
            for k in 0..d.int(7, 15) {
                let half = (15 - k) / 5;
                land.rect(x - half, y + k - 2, 2 * half + 1, 1, BLUE);
            }
        }
    }
    for i in 0..4 {
        let x = 150 + i * 210 + d.int(-30, 30);
        if let Some(y) = (215..340).find(|&y| land.at(x, y) && !land.at(x, y - 1)) {
            land.rect(x - 16, y - 34, 32, 4, WOOD);
            land.rect(x - 14, y - 30, 3, 32, WOOD);
            land.rect(x + 11, y - 30, 3, 32, WOOD);
        }
    }
}

fn snow(land: &mut Land, d: &mut Dice) {
    hills(land, d, 2, |d, x| {
        let ridge = 1.0 - d.wave(x, 88.0, 1).abs();
        58.0 + 130.0 * ridge * ridge + 12.0 * d.wave(x, 27.0, 2)
    });
    floating(land, d, 4, (84, 130), GROUND);
    for (i, (x, y)) in spots(land, d, 10).into_iter().enumerate() {
        match i {
            // boneco de neve
            1 | 8 => {
                land.oval(x, y - 5, 7, 7, PAPER);
                land.oval(x, y - 16, 5, 5, PAPER);
                land.rect(x - 5, y - 22, 11, 2, DARK);
                land.rect(x - 3, y - 27, 7, 5, DARK);
                land.rect(x - 4, y - 12, 9, 2, RED);
            }
            // pinheiro
            _ => {
                land.rect(x - 1, y - 6, 3, 8, WOOD);
                for k in 0..3 {
                    land.peak(x, y - 32 + k * 8, 5 + k * 3, 11, LEAF);
                }
            }
        }
    }
    if let Some((x, y)) = wide_spot(land, d, 20) {
        // iglu: oco, com a porta de um lado
        dome(land, x, y + 1, 22, PAPER);
        dome(land, x, y - 1, 17, 0);
        land.rect(x + 12, y - 12, 14, 12, 0);
        land.rect(x - 22, y, 45, 4, PAPER);
    }
}

/// Metade de cima de uma bola.
fn dome(land: &mut Land, cx: i32, y: i32, r: i32, m: u8) {
    for k in 0..r {
        let half = ((r * r - k * k) as f32).sqrt() as i32;
        land.rect(cx - half, y - k, 2 * half + 1, 1, m);
    }
}

fn desert(land: &mut Land, d: &mut Dice) {
    hills(land, d, 2, |d, x| {
        // mesas: degraus retos
        let t = 104.0 + 72.0 * d.wave(x, 78.0, 1);
        (t / 26.0).round() * 26.0 + 2.0 * d.wave(x, 15.0, 2)
    });
    floating(land, d, 3, (92, 130), GROUND);
    for (i, (x, y)) in spots(land, d, 9).into_iter().enumerate() {
        match i {
            // esqueleto de bicho grande
            2 | 7 => {
                land.rect(x - 22, y - 16, 40, 3, PAPER);
                for k in 0..5 {
                    land.rect(x - 20 + k * 8, y - 14, 2, 15, PAPER);
                }
                land.oval(x + 22, y - 14, 7, 6, PAPER);
                land.rect(x + 22, y - 17, 3, 3, DARK);
            }
            _ => {
                let tall = d.int(16, 26);
                land.rect(x - 2, y - tall, 5, tall + 2, LEAF);
                land.rect(x - 9, y - tall + 7, 7, 3, LEAF);
                land.rect(x - 9, y - tall + 2, 3, 6, LEAF);
                land.rect(x + 3, y - tall + 11, 7, 3, LEAF);
                land.rect(x + 7, y - tall + 5, 3, 7, LEAF);
            }
        }
    }
    if let Some((x, y)) = wide_spot(land, d, 34) {
        land.peak(x, y - 46, 46, 48, STONE);
        land.rect(x - 5, y - 11, 10, 13, 0);
    }
}

fn moon(land: &mut Land, d: &mut Dice) {
    hills(land, d, 2, |d, x| 92.0 + 34.0 * d.wave(x, 120.0, 1) + 7.0 * d.wave(x, 25.0, 2));
    for (x, y) in spots(land, d, 8) {
        let r = d.int(11, 21);
        land.carve(x as f32, (y - r / 3) as f32, r as f32);
    }
    for i in 0..9 {
        let (x, y, r) = (60 + i * 105 + d.int(-30, 30), d.int(70, 190), d.int(9, 19));
        land.oval(x, y, r + 5, r, if i % 3 == 0 { STONE } else { GROUND });
        land.carve((x + r / 2) as f32, (y - r) as f32, r as f32 / 2.5);
    }
    if let Some((x, y)) = wide_spot(land, d, 12) {
        // foguete pousado
        land.rect(x - 8, y - 42, 17, 38, PAPER);
        land.peak(x, y - 58, 8, 16, RED);
        land.oval(x, y - 30, 4, 4, BLUE);
        land.rect(x - 14, y - 14, 6, 16, RED);
        land.rect(x + 9, y - 14, 6, 16, RED);
        land.rect(x - 4, y - 4, 9, 4, DARK);
    }
}

fn cheese(land: &mut Land, d: &mut Dice) {
    // fatias grandes embaixo e pedaços voando
    for i in 0..4 {
        let (w, tall) = (d.int(170, 205), d.int(80, 150));
        let x0 = 30 + i * 232 + d.int(-6, 10);
        let slope = d.int(-34, 34);
        for x in 0..w {
            let top = H - tall + slope * x / w;
            land.rect(x0 + x, top, 1, H - top, GROUND);
        }
    }
    for i in 0..7 {
        let (x, y, w, h) = (30 + i * 130 + d.int(-10, 24), d.int(88, 172), d.int(62, 100), d.int(22, 34));
        for k in 0..w {
            // fatia: vai afinando para um lado
            let top = y + if i % 2 == 0 { h * k / w / 2 } else { h * (w - k) / w / 2 };
            land.rect(x + k, top, 1, y + h - top, GROUND);
        }
    }
    for _ in 0..46 {
        let (x, y, r) = (d.int(20, W - 20), d.int(100, H - 30), d.int(4, 13));
        land.carve(x as f32, y as f32, r as f32);
    }
    // palitos com azeitona
    for (x, y) in spots(land, d, 5) {
        land.rect(x - 1, y - 24, 2, 28, WOOD);
        land.oval(x, y - 22, 5, 5, LEAF);
        land.rect(x - 1, y - 23, 3, 2, RED);
    }
}

fn office(land: &mut Land, d: &mut Dice) {
    // carpete em pedaços (embaixo, o café)
    for i in 0..5 {
        land.rect(24 + i * 188, H - 26, 160, 26, GROUND);
    }
    for i in 0..5 {
        let x = 32 + i * 188 + d.int(-6, 6);
        let y = H - d.int(92, 138);
        let w = d.int(118, 148);
        land.rect(x, y, w, 6, DESK);
        land.rect(x + 6, y + 6, 5, H - y, DESK);
        land.rect(x + w - 11, y + 6, 5, H - y, DESK);
        // gaveteiro embaixo da mesa
        if d.rng.chance(0.6) {
            let h = H - 26 - y - 34;
            land.rect(x + w - 40, H - 26 - h, 29, h, METAL);
            for k in 1..=h / 14 {
                land.rect(x + w - 30, H - 26 - h + k * 14 - 8, 9, 2, DARK);
            }
        }
        let mx = x + d.int(22, 40);
        // monitor com um código na tela
        land.rect(mx - 2, y - 5, 18, 5, METAL);
        land.rect(mx + 4, y - 10, 6, 6, METAL);
        land.rect(mx - 14, y - 38, 42, 28, DARK);
        for k in 0..5 {
            land.rect(mx - 10 + (k % 3) * 4, y - 34 + k * 4, d.int(8, 22), 2, if k % 2 == 0 { BLUE } else { LEAF });
        }
        let ox = x + w - 34;
        match i % 3 {
            0 => {
                // caneca
                land.rect(ox, y - 15, 15, 15, RED);
                land.rect(ox + 15, y - 12, 5, 2, RED);
                land.rect(ox + 18, y - 12, 2, 8, RED);
                land.rect(ox + 15, y - 5, 5, 2, RED);
            }
            1 => {
                // pilha de livros
                for (k, m) in [BLUE, PAPER, RED, LEAF].into_iter().enumerate() {
                    let k = k as i32;
                    land.rect(ox - 4 + d.int(0, 5), y - 6 * (k + 1), 26, 6, m);
                }
            }
            _ => {
                // vaso com planta
                land.rect(ox, y - 12, 14, 12, WOOD);
                land.oval(ox + 7, y - 20, 11, 9, LEAF);
            }
        }
    }
    // prateleiras na parede, com livros
    for i in 0..5 {
        let (x, y, w) = (74 + i * 184 + d.int(-26, 26), d.int(104, 162), d.int(74, 104));
        land.rect(x, y, w, 5, DESK);
        let mut at = x + 6;
        for k in 0..d.int(3, 6) {
            let (bw, bh) = (d.int(5, 8), d.int(12, 19));
            land.rect(at, y - bh, bw, bh, [RED, BLUE, PAPER, LEAF, METAL][((k + i) % 5) as usize]);
            at += bw;
        }
    }
}

fn volcano(land: &mut Land, d: &mut Dice) {
    let mid = W / 2 + d.int(-60, 60);
    hills(land, d, 4, move |d, x| {
        let far = (x - mid as f32).abs();
        let cone = clamp(1.0 - far / 190.0, 0.0, 1.0);
        72.0 + 34.0 * d.wave(x, 64.0, 1) + 9.0 * d.wave(x, 21.0, 2) + 150.0 * cone * cone
    });
    // a cratera
    let top = H - 232;
    land.isle(mid, top - 20, 32, 72, 0);
    // colunas de pedra e pedaços voando
    for (i, (x, y)) in spots(land, d, 8).into_iter().enumerate() {
        if (x - mid).abs() < 60 {
            continue;
        }
        if i % 2 == 0 {
            for k in 0..4 {
                land.rect(x + k * 7 - 14, y - d.int(8, 28), 7, 34, STONE);
            }
        } else {
            // árvore seca
            land.rect(x - 1, y - 24, 3, 27, WOOD);
            land.rect(x - 9, y - 17, 9, 2, WOOD);
            land.rect(x - 9, y - 22, 2, 6, WOOD);
            land.rect(x + 2, y - 21, 8, 2, WOOD);
        }
    }
    floating(land, d, 6, (92, 150), STONE);
}
