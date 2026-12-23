//! Os mapas da Guerra de Clawds: o terreno de cada tema (ilhas, caverna, neve, deserto, lua, queijo,
//! escritório e vulcão), sorteado pela semente.
//!
//! Só contas simples (nada de seno do sistema): os dois PCs de uma guerra pela rede geram o mesmo
//! terreno, pixel por pixel, a partir da mesma semente.

pub mod desk;

pub use desk::Pane;

use crate::geom::clamp;
use crate::rng::Rng;
use crate::warpath::Paths;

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
/// Espeta quem encosta (os cactos).
pub const THORN: u8 = 11;
/// Daqui em diante é só desenho, não segura nada: o fundo das tocas (a cor é do tema), cipó e vela.
pub const BACK: u8 = 12;
pub const VINE: u8 = 13;
pub const SAIL: u8 = 14;
/// O fundo das janelas.
pub const PANE: u8 = 15;
/// Cor de cada material (posição = número; os dois primeiros e o fundo não usam).
pub const COLORS: [u32; 16] =
    [0, 0, 0xff8b5e3c, 0xff3f9b4b, 0xff8b8fa3, 0xffb6bfcc, 0xfff1f0ea, 0xff2b2f3a, 0xffd9534f, 0xff4aa8e0, 0xffc79a63, 0xff4f9a4a, 0, 0xff5c7a3a, 0xffe9e4d4, 0xff27304a];

/// Este material segura quem pisa?
pub fn solid(m: u8) -> bool {
    m != 0 && m < BACK
}

/// Altura do mar no começo, contando de baixo.
pub const SEA: i32 = 12;
/// Barco: metade da largura, quanto ele tem acima da linha da água e abaixo.
pub const BOAT_HALF: i32 = 22;
const BOAT_UP: i32 = 34;
const BOAT_DOWN: i32 = 5;
/// Até onde o desenho muda em volta do barco.
pub const BOAT_REACH: i32 = BOAT_UP + 4;
/// Folha de papel que a impressora cospe.
pub const SHEET_W: i32 = 28;
pub const SHEET_H: i32 = 3;

/// Lugares do mapa que aprontam alguma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Boca do vulcão.
    Vent,
    Printer,
    /// Ponta de uma estalactite.
    Spike,
    Rocket,
    /// Meio do barco; o `y` é a linha da água.
    Boat,
    /// Pé de um cacto.
    Cactus,
}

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
    /// As janelas abertas no PC de quem chamou.
    Desktop,
}

pub const MAPS: [Map; 8] = [Map::Isles, Map::Cave, Map::Snow, Map::Desert, Map::Moon, Map::Cheese, Map::Office, Map::Volcano];
/// Os mapas sorteados e a sua tela.
pub const PLACES: [Map; 9] =
    [Map::Isles, Map::Cave, Map::Snow, Map::Desert, Map::Moon, Map::Cheese, Map::Office, Map::Volcano, Map::Desktop];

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
            Map::Desktop => "Sua tela",
        }
    }

    /// Número na rede e no config.
    pub fn code(self) -> u8 {
        PLACES.iter().position(|m| *m == self).unwrap_or(0) as u8
    }

    pub fn from_code(n: u64) -> Option<Map> {
        PLACES.get(usize::try_from(n).ok()?).copied()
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
            Map::Desktop => "A tela azul está subindo!",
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
    pub spots: Vec<(Spot, i32, i32)>,
    /// Janelas abertas, da mais de cima para a mais de baixo.
    pub panes: Vec<Pane>,
}

impl Land {
    pub fn empty(w: i32, h: i32) -> Land {
        Land { w, h, cells: vec![0; (w * h) as usize], spots: Vec::new(), panes: Vec::new() }
    }

    pub fn mat(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    pub fn at(&self, x: i32, y: i32) -> bool {
        solid(self.mat(x, y))
    }

    pub fn has(&self, m: u8) -> bool {
        self.cells.contains(&m)
    }

    fn cacti(&self) -> Vec<(i32, i32)> {
        self.spots.iter().filter(|s| s.0 == Spot::Cactus).map(|s| (s.1, s.2)).collect()
    }

    pub fn spot(&self, kind: Spot) -> Option<(i32, i32)> {
        self.spots.iter().find(|s| s.0 == kind).map(|s| (s.1, s.2))
    }

    /// Folha de papel com o meio em (cx, cy), só onde é ar.
    pub fn sheet(&mut self, cx: f32, cy: f32) {
        self.fill_air(cx as i32 - SHEET_W / 2, cy as i32, SHEET_W, SHEET_H, PAPER);
    }

    fn fill_air(&mut self, x0: i32, y0: i32, w: i32, h: i32, m: u8) {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                if !self.at(x, y) {
                    self.set(x, y, m);
                }
            }
        }
    }

    /// Sobe um pixel o barco que boia na linha `sea` com o meio em `cx` (o que sobrou dele).
    pub fn float(&mut self, cx: i32, sea: i32) {
        // encostou o casco na terra: encalhou. Folha ele atropela
        let stuck = |x: i32, y: i32| self.mat(x, y) == WOOD && self.at(x, y - 1) && !matches!(self.mat(x, y - 1), WOOD | LEAF);
        if (sea - BOAT_UP..=sea + BOAT_DOWN).any(|y| (cx - BOAT_HALF..=cx + BOAT_HALF).any(|x| stuck(x, y))) {
            return;
        }
        for y in sea - BOAT_UP..=sea + BOAT_DOWN {
            for x in cx - BOAT_HALF..=cx + BOAT_HALF {
                let m = self.mat(x, y);
                if matches!(m, WOOD | SAIL | VINE) {
                    if !self.at(x, y - 1) || m == WOOD {
                        self.set(x, y - 1, m);
                    }
                    self.set(x, y, 0);
                }
            }
        }
    }

    /// Neste pixel, o círculo em (cx, cy) traz `origin` de volta? (O barco, que boia, fica de fora.)
    pub fn returns(&self, origin: &Land, cx: i32, cy: i32, r: i32, x: i32, y: i32) -> bool {
        let m = origin.mat(x, y);
        let floats = matches!(m, WOOD | SAIL | VINE) && self.spot(Spot::Boat).is_some_and(|b| (b.0 - x).abs() <= BOAT_HALF && y >= b.1 - BOAT_UP);
        (x - cx).pow(2) + (y - cy).pow(2) <= r * r && !floats && m != self.mat(x, y)
    }

    /// Dentro do círculo, a terra volta a ser a de `origin`.
    pub fn restore(&mut self, origin: &Land, cx: i32, cy: i32, r: i32) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if self.returns(origin, cx, cy, r, x, y) {
                    self.set(x, y, origin.mat(x, y));
                }
            }
        }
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
        self.fill_air(cx as i32 - WALL_W / 2, cy as i32 - WALL_H / 2, WALL_W, WALL_H, STONE);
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
    grow(map, seed, &[])
}

/// O terreno feito das janelas `panes`.
pub fn desk_land(seed: u64, panes: &[Pane]) -> Land {
    grow(Map::Desktop, seed, panes)
}

fn grow(map: Map, seed: u64, panes: &[Pane]) -> Land {
    let mut land = raw(map, seed, panes);
    let mut paths = connect(&mut land, map);
    for (x, y) in land.cacti() {
        // só onde dá para passar por cima e continuar
        let (old, before) = (land.clone(), paths.width(&paths.free));
        cactus(&mut land, x, y);
        let after = paths.after(&land, (x - 10, y - 90, x + 10, y + 90));
        if after.width(&after.free) + 24 < before {
            land = old;
        } else {
            paths = after;
        }
    }
    if let Some((x, sea)) = land.spot(Spot::Boat) {
        boat(&mut land, x, sea);
    }
    land
}

/// O terreno sem as escadinhas nem o barco (é mais rápido, e na miniatura nem dá para ver).
pub fn sketch(map: Map, seed: u64) -> Land {
    let mut land = raw(map, seed, &[]);
    land.cacti().into_iter().for_each(|(x, y)| cactus(&mut land, x, y));
    land
}

fn cactus(land: &mut Land, x: i32, y: i32) {
    // (a pirâmide pode ter mexido no chão depois do sorteio)
    let Some(foot) = land.top(x) else { return };
    if !(0..12).all(|d| land.at(x, foot + d)) {
        return; // isso é um degrau, não é chão
    }
    let tall = 14 + y % 5;
    let y = foot - tall;
    for (dx, y0, w, y1) in [(-2, y, 5, foot + 2), (-9, y + 7, 7, y + 10), (-9, y + 3, 3, y + 8), (3, y + 9, 7, y + 12), (7, y + 4, 3, y + 10)] {
        land.fill_air(x + dx, y0, w, y1 - y0, THORN);
    }
}

fn raw(map: Map, seed: u64, panes: &[Pane]) -> Land {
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
        Map::Desktop => desk::build(&mut land, &mut d, panes),
    }
    land
}

/// Bola de ar com o fundo da toca à vista.
fn hollow(land: &mut Land, cx: i32, cy: i32, r: i32) {
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r * r && matches!(land.mat(cx + x, cy + y), GROUND | STONE) {
                land.set(cx + x, cy + y, BACK);
            }
        }
    }
}

/// Túnel em linha reta; quem anda pisa 8 pixels abaixo da linha.
fn tunnel(land: &mut Land, (x0, y0): (i32, i32), (x1, y1): (i32, i32), r: i32) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=n {
        hollow(land, x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, r);
    }
}

/// Toca que atravessa o morro por baixo de (x, y): dos dois lados vai subindo até sair.
fn burrow(land: &mut Land, x: i32, y: i32) {
    for dir in [-1, 1] {
        let open = |land: &Land, x: i32, y: i32| !land.at(x, y) && land.mat(x, y) != BACK;
        for i in 0..150 {
            let (cx, cy) = (x + dir * i, y - (i - 24).max(0) * 2 / 5);
            if cx < 30 || cx > land.w - 30 || (i > 8 && open(land, cx, cy)) {
                break;
            }
            hollow(land, cx, cy, 8);
        }
    }
}

/// O ponto mais alto do chão entre as colunas `a` e `b`, sem contar o que voa.
fn summit(land: &Land, a: i32, b: i32) -> (i32, i32) {
    let ground = |x: i32| (0..land.h).rev().find(|&y| land.mat(x, y) != GROUND).map_or(0, |y| y + 1);
    (a..b).map(|x| (x, ground(x))).min_by_key(|&(x, y)| (y, (x - (a + b) / 2).abs())).unwrap_or((a, land.h))
}

/// Alarga o canal em `cut`, com a beirada redonda.
fn widen(land: &mut Land, cut: i32, half: i32) {
    for x in cut - half - 24..=cut + half + 24 {
        let shore = (x - cut).abs() - half;
        let keep = clamp(shore as f32 / 24.0, 0.0, 1.0).sqrt();
        let Some(top) = land.top(x) else { continue };
        let top = land.h - ((land.h - top) as f32 * keep) as i32;
        land.rect(x, 0, 1, top, 0);
    }
}

/// Um degrau solto com o meio em (x, y).
fn ledge(land: &mut Land, map: Map, x: i32, y: i32) {
    match map {
        // folha grande de cipó
        Map::Isles => {
            land.fill_air(x - 7, y, 15, 2, LEAF);
            land.fill_air(x - 5, y + 2, 11, 1, LEAF);
        }
        Map::Snow => {
            land.fill_air(x - 7, y, 15, 2, PAPER);
            land.fill_air(x - 5, y + 2, 11, 2, BLUE);
        }
        Map::Moon | Map::Volcano | Map::Desert => {
            land.fill_air(x - 7, y, 15, 3, STONE);
            land.fill_air(x - 4, y + 3, 9, 2, STONE);
        }
        // biscoito
        Map::Cheese => land.fill_air(x - 7, y, 15, 4, DESK),
        Map::Cave => land.fill_air(x - 7, y, 15, 3, WOOD),
        // um aviso daqueles de canto de tela
        Map::Desktop => {
            land.fill_air(x - 7, y, 15, 1, BLUE);
            land.fill_air(x - 7, y + 1, 15, 3, STONE);
        }
        // prateleirinha com um livro deitado
        Map::Office => {
            land.fill_air(x - 6, y, 13, 2, if x % 2 == 0 { RED } else { BLUE });
            land.fill_air(x - 7, y + 2, 15, 2, DESK);
        }
    }
}

/// Cipó, corda ou cabo de um degrau ao outro.
fn vine(land: &mut Land, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=n {
        // meio frouxa
        let sag = 4 * i * (n - i) / (n * n / 4).max(1) / 4;
        land.fill_air(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n + sag, 1, 1, VINE);
    }
}

/// Liga ao resto do mapa os pedaços de chão aonde não se chega (ou de onde não se sai), com degraus.
fn connect(land: &mut Land, map: Map) -> Paths {
    const TRIES: usize = 16;
    /// Desiste depois de tantos pedaços que não deram.
    const GIVE_UP: usize = 4;
    // Pedaço mais estreito que isso não vale uma escada (no deserto, os terraços são curtos).
    let worth = if map == Map::Desert { 12 } else { 26 };
    let paths = |land: &Land| Paths::new(land, H - SEA, map.gravity());
    let mut p = paths(land);
    let mut lost: Vec<(i32, i32)> = Vec::new();
    for _ in 0..TRIES {
        if lost.len() >= GIVE_UP {
            break;
        }
        let far = |s: (i32, i32)| lost.iter().all(|l| (l.0 - s.0).abs() + (l.1 - s.1).abs() > 12);
        let wide = p.runs().into_iter().filter(|&(a, b)| p.spots[b].0 - p.spots[a].0 >= worth);
        let Some((a, b)) = wide.into_iter().find(|&(a, b)| !p.free[a] && far(p.spots[a]) && p.spots[b].1 < H - SEA - 8) else { break };
        let home: Vec<(i32, i32)> = p.spots.iter().zip(&p.free).filter(|(s, on)| **on && s.0 % 4 == 0).map(|(s, _)| *s).collect();
        // das duas pontas, a que está mais perto; e a outra, se essa não der
        let mut ends = [(p.spots[a], -1), (p.spots[b], 1)].map(|(e, out)| {
            let from = (e.0 + out * 8, e.1);
            let cost = |q: &(i32, i32)| 2 * (q.0 - from.0).abs() + (q.1 - from.1).abs() + if (q.0 - from.0) * out < 0 { 60 } else { 0 };
            let near = home.iter().copied().min_by_key(|q| (cost(q), *q)).unwrap_or(from);
            (cost(&near), from, near, out)
        });
        ends.sort();
        let start = p.spots[a];
        let before = p.width(&p.free);
        let mut joined = false;
        for (_, from, near, out) in ends {
            let old = land.clone();
            stairs(land, map, from, near, out);
            let q = p.after(land, (from.0.min(near.0) - 30, from.1.min(near.1) - 6, from.0.max(near.0) + 30, from.1.max(near.1) + 12));
            if q.width(&q.free) > before {
                p = q;
                joined = true;
                break;
            }
            *land = old;
        }
        if !joined {
            lost.push(start);
        }
    }
    p
}

/// Degraus de `from` (na ponta de um pedaço, para o lado `out`) até `to`.
fn stairs(land: &mut Land, map: Map, from: (i32, i32), to: (i32, i32), out: i32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let n = ((dy.abs() + 20) / 21).max((dx.abs() + 10) / 32).max(1);
    let mut last = (from.0 - out * 6, from.1 + 2);
    for i in 1..n {
        // descendo reto: um para cada lado, para caber o pulo
        let zig = if dx.abs() / n < 18 { if i % 2 == 1 { 13 } else { -11 } } else { 0 };
        let (x, y) = (from.0 + dx * i / n + out * zig, from.1 + dy * i / n);
        let clear = (y - 13..y + 5).all(|yy| (x - 8..=x + 8).all(|xx| !land.at(xx, yy)));
        if clear {
            ledge(land, map, x, y);
            vine(land, last, (x, y - 1));
            last = (x, y + 4);
        }
    }
    vine(land, last, to);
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
    for i in 0..=48 {
        // a corda cede no meio
        let y = a + (b - a) * i / 48 + 6 * i * (48 - i) / 576;
        land.rect(cut - 24 + i, y, 1, 3, WOOD);
        if i % 12 == 0 {
            land.fill_air(cut - 24 + i, y - 8, 1, 8, VINE);
        }
        land.fill_air(cut - 24 + i, y - 8 + i % 2, 1, 1, VINE);
    }
}

/// Barco com a linha da água em `sea`.
fn boat(land: &mut Land, cx: i32, sea: i32) {
    for k in 0..9 {
        let half = BOAT_HALF - (k - 2).max(0) * 2;
        land.rect(cx - half, sea - 5 + k, 2 * half + 1, 1, WOOD);
    }
    land.rect(cx, sea - 33, 1, 28, VINE);
    for k in 0..18 {
        land.rect(cx + 1, sea - 32 + k, 1 + k * 3 / 4, 1, SAIL);
    }
}

fn isles(land: &mut Land, d: &mut Dice) {
    let cuts = hills(land, d, 3, |d, x| 108.0 + 46.0 * d.wave(x, 95.0, 1) + 16.0 * d.wave(x, 31.0, 2));
    // um canal largo, com um barco; nos outros, ponte
    let pick = d.int(0, 2) as usize;
    widen(land, cuts[pick], 31);
    cuts.iter().enumerate().filter(|(i, _)| *i != pick).for_each(|(_, cut)| bridge(land, *cut));
    land.spots.push((Spot::Boat, cuts[pick], H - SEA));
    let (x, y) = summit(land, cuts[1 - pick / 2] + 60, cuts[1 - pick / 2] + 180);
    burrow(land, x, y + 32);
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
    // na ponta, um trilho sobe da galeria de baixo para a de cima
    let left = d.rng.chance(0.5);
    let side = |x: i32| if left { x } else { W - 1 - x };
    let foot = (150..340).rev().find(|&y| !land.at(side(196), y)).map_or(300, |y| y + 1);
    for x in 22..196 {
        let y = 176 + (foot - 176) * (x - 22) / 174;
        land.rect(side(x), y - 30, 1, 30, 0);
        land.rect(side(x), y, 1, 26, GROUND);
        land.rect(side(x), y, 1, 1, METAL);
        if x % 7 < 3 {
            land.rect(side(x), y + 1, 1, 2, WOOD);
        }
    }
    // estalactites no teto e escoras de mina
    for i in 0..9 {
        let x = 60 + i * 100 + d.int(-20, 20);
        if let Some(y) = (30..120).find(|&y| land.at(x, y - 1) && !land.at(x, y)) {
            let long = d.int(7, 15);
            // umas soltas (caem), outras cravadas
            if i % 2 == 0 {
                land.spots.push((Spot::Spike, x, y));
                continue;
            }
            for k in 0..long {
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
    let cuts = hills(land, d, 2, |d, x| {
        // encostas compridas, boas de escorregar
        let w = d.wave(x, 104.0, 1);
        let ridge = 1.0 - w * w;
        52.0 + 132.0 * ridge * ridge + 7.0 * d.wave(x, 34.0, 2)
    });
    // cavernas de gelo por baixo dos picos
    for (a, b) in [(50, cuts[0] - 40), (cuts[0] + 40, cuts[1] - 40), (cuts[1] + 40, W - 50)] {
        let (x, y) = summit(land, a, b);
        burrow(land, x, y + d.int(34, 46));
    }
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
            // baixo o bastante para pular por cima; plantado no fim, se não fechar a passagem
            _ => land.spots.push((Spot::Cactus, x, y)),
        }
    }
    if let Some((x, y)) = wide_spot(land, d, 14) {
        // terreno plano para a obra
        for i in -84..=84 {
            let slack = (i32::abs(i) - 70).max(0) * 3;
            let top = land.top(x + i).unwrap_or(H).clamp(y - slack, y + slack);
            if (24..W - 24).contains(&(x + i)) {
                land.rect(x + i, y - 70, 1, top - y + 70, 0);
                land.rect(x + i, top, 1, H - top, GROUND);
            }
        }
        // pirâmide com um corredor embaixo e outro em cima, que sai por um lado só
        let side = if d.rng.chance(0.5) { 1 } else { -1 };
        land.peak(x, y - 64, 66, 66, STONE);
        let mut inside = |x0: i32, x1: i32, y0: i32, h: i32| {
            for yy in y0..y0 + h {
                for i in x0..x1 {
                    if land.mat(x + side * i, yy) == STONE {
                        land.set(x + side * i, yy, BACK);
                    }
                }
            }
        };
        inside(-70, 70, y - 14, 14);
        inside(-24, 60, y - 41, 14);
        inside(-24, -8, y - 28, 15);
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
        // a plataforma do foguete
        land.rect(x - 16, y - 50, 33, 50, 0);
        land.rect(x - 16, y, 33, 4, METAL);
        land.spots.push((Spot::Rocket, x, y));
    }
    let (a, b) = if d.rng.chance(0.5) { (60, 260) } else { (W - 260, W - 60) };
    let (x, y) = summit(land, a, b);
    burrow(land, x, y + 32);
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
    for _ in 0..40 {
        let (x, y, r) = (d.int(20, W - 20), d.int(100, H - 30), d.int(4, 13));
        land.carve(x as f32, y as f32, r as f32);
    }
    // túneis de um lado ao outro de cada fatia, com salões no caminho
    for i in 0..4 {
        let x0 = 24 + i * 232;
        let deep = |land: &Land, x: i32| summit(land, x - 4, x + 4).1;
        let mut at = (x0, deep(land, x0 + 14) + 34);
        for k in 1..=5 {
            let x = x0 + k * 44;
            let low = (deep(land, x.min(x0 + 200)) + d.int(20, 44)).min(H - SEA - 14);
            let next = (x, low.clamp(at.1 - 30, at.1 + 30));
            tunnel(land, at, next, 8);
            if k < 5 {
                hollow(land, next.0, next.1 - 3, d.int(10, 13));
            }
            at = next;
        }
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
    let mut side: Option<(i32, i32)> = None;
    for i in 0..5 {
        let x = 32 + i * 188 + d.int(-6, 6);
        let y = H - d.int(92, 138);
        let w = d.int(118, 148);
        // gavetas abertas nos lados das mesas, uma de cada lado do vão: é a escada
        if let Some((x0, y0)) = side.replace((x + w, y)) {
            let long = ((x - x0) / 2 - 4).clamp(12, 24);
            for k in 1..=4 {
                let right = k % 2 == 0;
                let (gx, gy) = (if right { x - long } else { x0 }, if right { y } else { y0 } + k * 21);
                if gy < H - 42 {
                    land.rect(gx, gy, long, 5, METAL);
                    land.rect(if right { gx } else { gx + long - 2 }, gy, 2, 5, DARK);
                }
            }
        }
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
        // cadeira de rodinha: assento e encosto
        let seat = x + d.int(24, 40);
        land.rect(seat, H - 44, 24, 4, BLUE);
        land.rect(seat + 11, H - 40, 3, 11, DARK);
        land.rect(seat + 4, H - 29, 17, 3, DARK);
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
            _ if i == 2 => {
                // a impressora, com papel na bandeja
                land.rect(ox - 8, y - 14, 30, 14, METAL);
                land.rect(ox - 5, y - 10, 24, 3, DARK);
                land.rect(ox - 1, y - 20, 14, 6, PAPER);
                land.spots.push((Spot::Printer, ox + 6, y - 7));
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
    land.spots.push((Spot::Vent, mid, top + 48));
    // túneis de lava seca por dentro do cone, e a chaminé que cai neles
    burrow(land, mid, H - 118);
    tunnel(land, (mid, top + 44), (mid, H - 124), 9);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Folha com o mapa inteiro em texto, para olhar: `cargo test map_report -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn map_report() {
        for map in PLACES {
            let (mut wide, mut worst, mut ms, mut slow) = (0, 9999, 0.0, 0.0f64);
            for seed in 0..24 {
                let t = std::time::Instant::now();
                let land = generate(map, seed);
                let took = t.elapsed().as_secs_f64() * 1000.0;
                (ms, slow) = (ms + took, slow.max(took));
                let p = Paths::new(&land, H - SEA, map.gravity());
                let w = p.width(&p.free);
                (wide, worst) = (wide + w, worst.min(w));
            }
            println!("{:<11} ligado: média {} pior {} | gerar: média {:.0} ms pior {:.0} ms", map.name(), wide / 24, worst, ms / 24.0, slow);
        }
    }
}
