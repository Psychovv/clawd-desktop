//! O cenário da guerra: céu pontilhado, sol e estrelas, três camadas de paisagem por mapa, nuvens
//! que andam com o vento, a água e a luz das explosões. Tudo é montado num quadro pequeno, um ponto
//! por pixel do sprite, e só no fim é esticado para o tamanho da janela.

use super::omen::Omen;
use super::{mix, speck, theme, Cam, Theme};
use crate::canvas::Canvas;
use crate::war::War;
use crate::warmap::Map;

/// Quanto cada camada anda quando a câmera anda: a de longe quase não sai do lugar.
const SLOW: [f32; 3] = [0.12, 0.26, 0.45];
/// Tons do céu; entre um e outro, pontinhos.
const TONES: f32 = 13.0;
/// Janela com mais pontos que isso é montada em pedaços, um por núcleo.
const BIG: usize = 1_500_000;
/// Onde fica o vulcão grande da paisagem.
const FAR_VENT: i32 = 290;
/// Até onde o brilho da lava sobe.
const GLOW: i32 = 46;

/// Limiar do pontilhado (matriz de Bayer), de 0 a 1.
pub(super) fn bayer(x: i32, y: i32) -> f32 {
    const M: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    (M[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0
}

/// Mistura `k` de 256 de `b` em `a` (cores cheias).
pub(super) fn blend(a: u32, b: u32, k: u32) -> u32 {
    let pair = |a: u32, b: u32| ((a & 0xff00ff) * (256 - k) + (b & 0xff00ff) * k) >> 8 & 0xff00ff;
    0xff000000 | pair(a, b) | pair(a >> 8, b >> 8) << 8
}

/// Número de 0 a 1, fixo para cada (i, n).
fn luck(i: i32, n: i32) -> f32 {
    (speck(i, n) % 1000) as f32 / 1000.0
}

/// Uma luz no mapa: explosão, brasa, foguete.
#[derive(Clone, Copy)]
pub(super) struct Light {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// De 0 a 1.
    pub power: f32,
    pub color: u32,
}

struct Cloud {
    x: f32,
    y: i32,
    speed: f32,
    shape: usize,
    /// Atrás das montanhas?
    behind: bool,
}

pub(super) struct Scene {
    map: Map,
    /// Tamanho do mapa.
    size: (i32, i32),
    layers: [Canvas; 3],
    /// Cada linha do céu, de cima do mapa para baixo; o desenho se repete de 4 em 4.
    sky: Vec<[u32; 4]>,
    /// Sol, lua ou planeta: desenho e lugar no céu.
    orb: Option<(Canvas, f32, i32)>,
    shapes: Vec<Canvas>,
    clouds: Vec<Cloud>,
    /// Só no parque.
    omen: Option<Omen>,
    /// Quanto o vento já empurrou as nuvens, e com que força empurra agora.
    drift: f32,
    breeze: f32,
    at: u64,
}

impl Scene {
    pub fn new(map: Map) -> Scene {
        let th = theme(map);
        let size = map.size();
        let rows = size.1 + super::SKY_ROOM + 1;
        let sky = (0..rows)
            .map(|y| {
                let k = y as f32 / rows as f32 * TONES;
                std::array::from_fn(|x| mix(th.sky[0], th.sky[1], (k.floor() + f32::from(k.fract() > bayer(x as i32, y))) / TONES))
            })
            .collect();
        let shapes: Vec<Canvas> = if th.cloud == 0 { Vec::new() } else { (0..5).map(|n| puff(n, th)).collect() };
        let clouds = (0..if shapes.is_empty() { 0 } else { (size.0 + 350) / 119 })
            .map(|i| Cloud {
                x: (i * 119) as f32 + 70.0 * luck(i, 50),
                y: 4 + (luck(i, 51) * 128.0) as i32,
                speed: 0.5 + 0.7 * luck(i, 52),
                shape: i as usize % 5,
                behind: i % 3 > 0,
            })
            .collect();
        Scene { map, size, layers: [0, 1, 2].map(|n| layer(map, n)), sky, orb: orb(map), shapes, clouds, omen: Omen::new(map), drift: 0.0, breeze: 0.0, at: 0 }
    }

    /// O tempo passou: o vento leva as nuvens.
    pub fn tick(&mut self, war: &War, cam: &Cam) {
        let dt = war.now.saturating_sub(self.at).min(100) as f32 / 1000.0;
        self.at = war.now;
        self.breeze += (war.wind * 34.0 - self.breeze) * (dt * 1.5).min(1.0);
        self.drift += self.breeze * dt;
        if let Some(omen) = &mut self.omen {
            omen.tick(war, cam, dt);
        }
    }

    /// A visita desta vez já passou?
    pub fn gone(&self, war: &War) -> bool {
        self.omen.as_ref().is_some_and(|k| k.gone(war))
    }

    /// Monta o cenário e a terra em `c`, já no tamanho da janela.
    pub fn draw(&self, c: &mut Canvas, land: &Canvas, war: &War, cam: &Cam, lights: &[Light]) {
        let (s, w) = (cam.s as usize, c.w);
        let top = cam.top() as usize * w;
        let area = &mut c.px[top..top + cam.vh as usize * s * w];
        let paint = |from: i32, part: &mut [u32]| {
            let mut line = vec![0u32; cam.vw as usize];
            for (i, rows) in part.chunks_mut(s * w).enumerate() {
                self.row(&mut line, from + i as i32, land, war, cam, lights);
                let (first, rest) = rows.split_at_mut(w);
                for (out, p) in first.chunks_exact_mut(s).zip(&line) {
                    out.fill(*p);
                }
                rest.chunks_exact_mut(w).for_each(|r| r.copy_from_slice(first));
            }
        };
        let cores = if area.len() < BIG { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(4) };
        if cores == 1 {
            return paint(0, area);
        }
        let each = (cam.vh as usize).div_ceil(cores);
        let paint = &paint;
        std::thread::scope(|sc| {
            for (i, part) in area.chunks_mut(each * s * w).enumerate() {
                sc.spawn(move || paint((i * each) as i32, part));
            }
        });
    }

    /// Uma linha da janela, um ponto por pixel do sprite.
    fn row(&self, line: &mut [u32], y: i32, land: &Canvas, war: &War, cam: &Cam, lights: &[Light]) {
        let (cx, cy) = (cam.x.round() as i32, cam.y.round() as i32);
        let wy = y + cy;
        let sky = &self.sky[(wy + super::SKY_ROOM).clamp(0, self.sky.len() as i32 - 1) as usize];
        line.iter_mut().enumerate().for_each(|(x, p)| *p = sky[x & 3]);
        if matches!(self.map, Map::Moon | Map::Park) {
            for i in 0..self.size.0 / 10 {
                let n = speck(i, 77);
                let twinkle = (war.now / 400 + i as u64) % 9;
                if (n / 1997 % (self.size.1 as u32 + 40)) as i32 == wy + super::SKY_ROOM && twinkle > 0 {
                    let x = ((n % 1997) as f32 - cam.x * 0.03).rem_euclid(self.size.0 as f32) as usize;
                    if let Some(p) = line.get_mut(x) {
                        *p = if twinkle < 3 { 0xff7d80a8 } else { 0xffd6d8f0 };
                    }
                }
            }
        }
        let over = |line: &mut [u32], src: &Canvas, x0: i32, sy: i32| {
            if (0..src.h as i32).contains(&sy) {
                let (a, b) = (x0.max(0), (x0 + src.w as i32).min(line.len() as i32));
                if a < b {
                    let from = sy as usize * src.w + (a - x0) as usize;
                    for (p, q) in line[a as usize..b as usize].iter_mut().zip(&src.px[from..]) {
                        if *q != 0 {
                            *p = *q;
                        }
                    }
                }
            }
        };
        if let Some((orb, x, up)) = &self.orb {
            over(line, orb, (x * cam.vw as f32 - cam.x * 0.03) as i32, y - up + (cam.y * 0.15) as i32);
        }
        let sheep = |line: &mut [u32], behind: bool| {
            let slow = if behind { 0.08 } else { 0.18 };
            for k in self.clouds.iter().filter(|k| k.behind == behind) {
                let shape = &self.shapes[k.shape];
                // dá a volta fora da janela, seja qual for o tamanho dela
                let round = (self.size.0 + 2 * shape.w as i32) as f32;
                let x = (k.x + self.drift * k.speed - cam.x * slow).rem_euclid(round) as i32 - shape.w as i32;
                over(line, shape, x, y - k.y + (cam.y * slow * 1.5) as i32);
            }
        };
        sheep(line, true);
        // o palhaço fica atrás da cidade; a cobra, entre um morro e outro
        let depth = if self.map == Map::Jungle { 2 } else { 0 };
        for (n, (layer, slow)) in self.layers.iter().zip(SLOW).enumerate() {
            if n == 1 {
                sheep(line, false);
            }
            if n == depth {
                if let Some((pic, x, top)) = self.omen.as_ref().and_then(|k| k.shown(cam)) {
                    over(line, pic, x, y - top);
                }
            }
            // embaixo de tudo, o fundo da camada bate com o da janela
            let rest = (self.size.1 - cam.vh) as f32 - cam.y;
            let sy = y + layer.h as i32 - cam.vh - (rest * slow * 0.7) as i32;
            over(line, layer, -((cam.x * slow) as i32), if self.map == Map::Cave { sy.max(0) } else { sy });
        }
        if (0..land.h as i32).contains(&wy) {
            let from = wy as usize * land.w + cx as usize;
            for (p, q) in line.iter_mut().zip(&land.px[from..]) {
                if *q != 0 {
                    *p = *q;
                }
            }
        }
        self.shine(line, wy, cx, war, lights);
        self.water(line, wy, cx, land, war);
    }

    /// Luz das explosões e da lava, em degraus pontilhados.
    fn shine(&self, line: &mut [u32], wy: i32, cx: i32, war: &War, lights: &[Light]) {
        let th = theme(self.map);
        if self.map == Map::Volcano {
            let up = war.world.sea as i32 - wy;
            if (0..GLOW).contains(&up) {
                let k = (1.0 - up as f32 / GLOW as f32).powi(2) * 5.0 * (0.92 + 0.08 * (war.now as f32 / 300.0).sin());
                let tone: [u32; 4] = std::array::from_fn(|x| (k.floor() + f32::from(k.fract() > bayer(x as i32 + cx, wy))) as u32 * 22);
                line.iter_mut().enumerate().for_each(|(x, p)| *p = blend(*p, th.foam, tone[x & 3]));
            }
        }
        for l in lights {
            let dy = wy as f32 - l.y;
            if dy.abs() >= l.r {
                continue;
            }
            let half = (l.r * l.r - dy * dy).sqrt();
            let a = ((l.x - half) as i32 - cx).max(0);
            let b = ((l.x + half) as i32 - cx).min(line.len() as i32);
            for x in a..b {
                let dx = (x + cx) as f32 - l.x;
                let k = (1.0 - (dx * dx + dy * dy).sqrt() / l.r) * l.power * 6.0;
                let tone = k.floor() + f32::from(k.fract() > bayer(x + cx, wy));
                line[x as usize] = blend(line[x as usize], l.color, (tone * 24.0).clamp(0.0, 200.0) as u32);
            }
        }
    }

    /// A água (ou lava, molho, café): espuma em cima, reflexo da terra e riscos de luz.
    fn water(&self, line: &mut [u32], wy: i32, cx: i32, land: &Canvas, war: &War) {
        let sea = war.world.sea;
        if (wy as f32) < sea - 4.0 {
            return;
        }
        let th = theme(self.map);
        let t = war.now as f32 / 1000.0;
        let flat = 0xff000000 | (th.sea & 0xffffff);
        let thick = (th.sea >> 24) + 1;
        let lava = matches!(self.map, Map::Volcano);
        let rock = |x: i32, y: i32| (0..land.h as i32).contains(&y) && (0..land.w as i32).contains(&x) && land.px[y as usize * land.w + x as usize] != 0;
        for (i, p) in line.iter_mut().enumerate() {
            let x = i as i32 + cx;
            let d = wy - surface(sea, x, t);
            if d < 0 {
                continue;
            }
            // mais funda, mais escura
            let mut color = if d < 60 { flat } else { blend(flat, 0xff000000, (d - 60).clamp(0, 90) as u32 / 10 * 6) };
            let streak = speck((x + (t * 9.0) as i32 * if d / 3 % 2 == 0 { 1 } else { -1 }) / 7, d / 3 * 3 + 900) % 31;
            if d < 30 && !lava {
                let sway = ((d as f32 * 0.7 + t * 3.0).sin() * (1.0 + d as f32 * 0.08)) as i32;
                if rock(x + sway, sea as i32 - d - 2) {
                    color = blend(color, land.px[(sea as i32 - d - 2) as usize * land.w + (x + sway) as usize], (70 - 2 * d) as u32);
                }
            }
            if d > 2 && streak == 0 && d % 3 == 0 {
                color = blend(color, th.foam | 0xff000000, if lava { 150 } else { 70 });
            }
            let shore = rock(x - 3, wy) != rock(x + 3, wy);
            *p = match d {
                0 => blend(*p, th.foam | 0xff000000, (th.foam >> 24) + 1),
                1 => blend(blend(*p, color, thick), th.foam | 0xff000000, 80),
                2..=5 if shore && speck(x / 2 + (t * 4.0) as i32, d) % 5 < 3 => blend(color, th.foam | 0xff000000, 170),
                _ => blend(*p, color, thick),
            };
        }
    }
}

/// Altura da onda na coluna `x`.
pub(super) fn surface(sea: f32, x: i32, t: f32) -> i32 {
    // blocos de 4 pixels
    let x = x.div_euclid(4) as f32 * 4.0;
    (sea + ((x / 17.0 + t * 1.6).sin() * 1.3 + (x / 7.0 - t).sin() * 0.7).round()) as i32
}

/// Uma nuvem: montinhos em cima de uma base reta, clara em cima e na sombra embaixo.
fn puff(n: i32, th: &Theme) -> Canvas {
    let (w, h) = (46 + n * 11, 15 + n * 2);
    let mut c = Canvas::new(w as usize, h as usize);
    let lumps: Vec<(f32, f32, f32)> = (0..5 + n)
        .map(|i| {
            let k = (i as f32 + 0.5) / (5 + n) as f32;
            let r = (h as f32 * (0.3 + 0.42 * (k * std::f32::consts::PI).sin()) * (0.8 + 0.3 * luck(i, n + 60))).max(3.0);
            (r + k * (w as f32 - 2.0 * r), h as f32 - r * 0.8, r)
        })
        .collect();
    let inside = |x: i32, y: i32| y < h && lumps.iter().any(|(a, b, r)| ((x as f32 - a).powi(2) + ((y as f32 - b) * 1.15).powi(2)) < r * r);
    for y in 0..h {
        for x in 0..w {
            if inside(x, y) {
                let k = y as f32 / h as f32;
                let shade = k * 1.5 - 0.35 > bayer(x, y);
                let lit = !inside(x - 1, y - 2);
                let color = if lit { mix(th.cloud, 0xffffffff, 0.35) } else if shade { mix(th.cloud, th.sky[0], 0.3) } else { th.cloud };
                c.px[(y * w + x) as usize] = color;
            }
        }
    }
    c
}

/// O que brilha no céu: desenho, lugar (fração da largura) e altura.
fn orb(map: Map) -> Option<(Canvas, f32, i32)> {
    let (r, core, halo, at, up): (i32, u32, u32, f32, i32) = match map {
        Map::Isles => (11, 0xfffff3b8, 0xffd9eefa, 0.2, 16),
        Map::Snow => (10, 0xfffdf6e0, 0xffb9cde6, 0.22, 18),
        Map::Desert => (17, 0xfffff0bd, 0xfff8c27a, 0.24, 18),
        Map::Cheese => (14, 0xffffd9c2, 0xffd08aa0, 0.2, 20),
        Map::Park => (13, 0xffe9e4f5, 0xff5a4a86, 0.14, 14),
        Map::Moon => (19, 0xff3f86d6, 0xff15152c, 0.2, 14),
        Map::Cave | Map::Office | Map::Volcano | Map::Desktop | Map::Jungle => return None,
    };
    let big = if map == Map::Moon { r + 3 } else { r * 2 };
    let mut c = Canvas::new(2 * big as usize + 1, 2 * big as usize + 1);
    for y in -big..=big {
        for x in -big..=big {
            let d = ((x * x + y * y) as f32).sqrt();
            let color = if d <= r as f32 {
                if map == Map::Moon {
                    // a Terra, com continentes, nuvens e a sombra de um lado
                    let shape = (x as f32 / 5.0 + 1.0).sin() + (y as f32 / 4.0 + x as f32 / 9.0).cos();
                    let base = if y.abs() > r - 4 || (shape > 0.2 && (y + x / 4).rem_euclid(9) == 0) { 0xfff1f5fb } else if shape > 0.55 { 0xff4d9c52 } else { core };
                    if (x + y) as f32 / r as f32 > 0.35 + bayer(x + 64, y + 64) * 0.5 { mix(base, 0xff07070f, 0.65) } else { base }
                } else {
                    core
                }
            } else if (d - r as f32) / (big - r) as f32 + 0.25 < bayer(x + 64, y + 64) {
                halo
            } else {
                continue;
            };
            c.px[((y + big) * (2 * big + 1) + x + big) as usize] = color;
        }
    }
    Some((c, at, up))
}

/// Morros feitos de ondas, de 0 a 1.
fn waves(x: f32, n: f32) -> f32 {
    0.5 + 0.28 * (x / 47.0 + n * 2.1).sin() + 0.15 * (x / 19.0 + n * 5.3).sin() + 0.07 * (x / 7.0 + n).sin()
}

/// Picos pontudos: a altura do mais alto que cobre `x`. `wide`: distância entre eles.
fn peaks(x: i32, wide: i32, slope: f32, n: i32) -> f32 {
    let i = x.div_euclid(wide);
    let one = |k: i32| {
        let mid = (k as f32 + 0.25 + 0.5 * luck(k, n)) * wide as f32;
        0.55 + 0.45 * luck(k, n + 1) - (x as f32 - mid).abs() / wide as f32 * slope
    };
    (i - 2..=i + 2).map(one).fold(0.0, f32::max)
}

/// Uma camada da paisagem (0: a mais longe).
fn layer(map: Map, n: usize) -> Canvas {
    // o fundo dela é o fundo do mapa
    let (w, tall_px) = (map.size().0, map.size().1 + super::SKY_ROOM);
    let mut c = Canvas::new(w as usize, tall_px as usize);
    let th = theme(map);
    let base = [th.far[0], th.far[1], mix(th.far[1], th.deep, 0.22)][n];
    let mist = mix(base, th.sky[1], 0.45);
    let nf = n as f32;
    // a silhueta, coluna por coluna, contando de baixo
    let tall = |x: i32| -> i32 {
        let xf = x as f32;
        let h = match (map, n) {
            (Map::Isles, 0) => 96.0 + 46.0 * (waves(xf * 0.8, 1.0) - 0.45).max(0.0) * 2.0,
            (Map::Isles, _) => 105.0 - 42.0 * nf + 54.0 * waves(xf, nf),
            (Map::Cave, 0) => 70.0 + 60.0 * waves(xf, 0.0) + 70.0 * (peaks(x, 70, 3.2, 5) - 0.35).max(0.0),
            (Map::Cave, _) => 74.0 - 34.0 * nf + 40.0 * waves(xf, nf) + 90.0 * (peaks(x, 90 - 20 * n as i32, 4.4, 5 + n as i32) - 0.45).max(0.0),
            (Map::Snow, 0) => 70.0 + 125.0 * peaks(x, 120, 0.95, 3),
            (Map::Snow, 1) => 52.0 + 92.0 * peaks(x, 78, 0.95, 8),
            (Map::Snow, _) => 34.0 + 46.0 * waves(xf, 3.0),
            (Map::Desert, 0) => {
                // mesas de pedra
                let k = x.div_euclid(86);
                let (left, wide) = (10 + (luck(k, 4) * 20.0) as i32, 28 + (luck(k, 5) * 30.0) as i32);
                let inside = (x.rem_euclid(86) - left).min(left + wide - x.rem_euclid(86));
                let up = if luck(k, 6) > 0.35 { (40.0 + 46.0 * luck(k, 7)).min((inside + 4).max(0) as f32 * 7.0) } else { 0.0 };
                86.0 + 14.0 * waves(xf, 1.0) + up
            }
            (Map::Desert, 1) => 62.0 + 26.0 * waves(xf * 0.8, 2.0) + 78.0 * (peaks(x, 250, 3.4, 12) - 0.3).max(0.0),
            (Map::Desert, _) => 26.0 + 44.0 * waves(xf * 0.7, 4.0),
            (Map::Moon, 0) => 78.0 + 60.0 * peaks(x, 90, 1.3, 21),
            (Map::Moon, _) => 88.0 - 34.0 * nf + 36.0 * waves(xf, nf + 6.0) + if x.rem_euclid(150) < 44 { 5.0 } else { 0.0 },
            (Map::Cheese, 0) => 74.0 + 88.0 * (1.0 - x.rem_euclid(134) as f32 / 134.0) * f32::from(luck(x.div_euclid(134), 9) > 0.2),
            (Map::Cheese, _) => 100.0 - 40.0 * nf + 46.0 * waves(xf, nf + 2.0),
            (Map::Office, 0) => 92.0 + 112.0 * luck(x.div_euclid(31), 14).powf(1.4),
            (Map::Office, 1) => 54.0 + 84.0 * luck(x.div_euclid(43), 15),
            (Map::Office, _) => 40.0 + if x.rem_euclid(96) < 92 { 12.0 } else { 16.0 },
            // a cidade lá longe, as árvores e a cerca
            (Map::Park, 0) => 52.0 + 92.0 * luck(x.div_euclid(29), 14).powf(1.6),
            (Map::Park, 1) => 50.0 + 26.0 * waves(xf * 1.4, 2.0) + 6.0 * waves(xf * 5.0, 3.0),
            (Map::Park, _) => 24.0 + 10.0 * waves(xf * 0.8, 5.0) + if x.rem_euclid(9) < 5 { 9.0 } else { 5.0 },
            // serras de mata, uma atrás da outra
            (Map::Jungle, 0) => 230.0 + 240.0 * peaks(x, 330, 0.8, 9),
            (Map::Jungle, 1) => 200.0 + 60.0 * waves(xf * 0.6, nf) + 16.0 * waves(xf * 2.0, 3.0) + 5.0 * waves(xf * 7.0, nf),
            // (a da frente é baixa: a cobra se ergue atrás dela)
            (Map::Jungle, _) => 92.0 + 16.0 * waves(xf * 0.6, nf) + 8.0 * waves(xf * 2.0, 3.0) + 5.0 * waves(xf * 7.0, nf),
            (Map::Volcano, 0) => {
                // o vulcão grande lá longe
                let d = (xf - FAR_VENT as f32).abs();
                (78.0 + 40.0 * peaks(x, 74, 1.5, 31)).max((190.0 - (d - 13.0).max(0.0) * 0.95).min(184.0 + 4.0 * waves(xf * 4.0, 0.0)))
            }
            // papel de parede: faixas largas e macias
            (Map::Desktop, _) => 150.0 - 50.0 * nf + (96.0 - 12.0 * nf) * (waves(xf * (0.34 + 0.05 * nf), nf * 1.7 + 1.0) - 0.5) * 1.6,
            (Map::Volcano, _) => 34.0 - 14.0 * (nf - 1.0) + (108.0 - 32.0 * nf) * peaks(x, 60 + 20 * n as i32, 1.5, 32 + n as i32),
        };
        h as i32
    };
    let tops: Vec<i32> = (-2..w + 2).map(tall).collect();
    let top = |x: i32| tall_px - tops[(x + 2).clamp(0, w + 3) as usize];
    for x in 0..w {
        let t = top(x);
        for y in t.max(0)..tall_px {
            let d = y - t;
            // a neblina sobe do chão
            let fog = ((y - tall_px + 105) as f32 / 105.0).clamp(0.0, 1.0) * 4.0;
            let fog = (fog.floor() + f32::from(fog.fract() > bayer(x, y))) / 4.0;
            let lit = d < 2 && top(x - 1) >= t;
            let mut color = if lit { mix(base, th.sky[1], 0.35) } else { base };
            match (map, n) {
                (Map::Isles, 0) if y >= tall_px - 96 => {
                    // o mar ao longe
                    let dash = speck(x / 9, y / 3) % 13 == 0 && y % 3 == 0;
                    color = if dash { mix(base, 0xffffffff, 0.4) } else { mix(base, th.sea | 0xff000000, 0.25) };
                }
                (Map::Jungle, _) if d < 7 + (speck(x / 3, 3) % 7) as i32 && speck(x / 2, y / 2) % 4 > 0 => color = mix(color, th.top[0], 0.22),
                (Map::Isles, _) if d < 6 + (speck(x / 3, 3) % 5) as i32 => color = mix(color, th.top[1], 0.3),
                (Map::Snow, 0 | 1) => {
                    // neve no pico, com a barra em zigue-zague
                    let line = tall_px - if n == 0 { 128 } else { 92 } + (x * 5 / 4 % 9 - 4).abs() * 2 + (speck(x / 4, 5) % 5) as i32;
                    if y < line {
                        color = if top(x + 2) > t { mix(0xffffffff, base, 0.35) } else { 0xfff7fbff };
                    } else if top(x + 2) > t {
                        color = mix(base, th.deep, 0.14);
                    }
                }
                (Map::Desert, 0) if (y / 7) % 2 == 0 && d > 2 && y < tall_px - 96 => color = mix(base, th.deep, 0.07),
                (Map::Desert, 1) if y < tall_px - 88 => {
                    // pirâmide: um lado no sol, o outro na sombra
                    color = if top(x + 2) > t { mix(base, th.deep, 0.3) } else if y % 6 == 0 { mix(base, th.deep, 0.1) } else { mix(base, th.sky[1], 0.2) };
                }
                (Map::Desert, 2) if (d as f32 + (x as f32 / 13.0).sin() * 3.0) as i32 % 11 == 5 => color = mix(base, th.sky[1], 0.16),
                (Map::Moon, _) => {
                    let k = speck(x.div_euclid(23), y.div_euclid(13) + n as i32 * 40);
                    let (dx, dy) = (x.rem_euclid(23) - 11, (y.rem_euclid(13) - 6) * 2);
                    let r = 3 + (k % 6) as i32;
                    if k % 3 == 0 && d > 9 && dx * dx + dy * dy < r * r {
                        color = if dy < -r / 3 { mix(base, 0xff000000, 0.3) } else { mix(base, th.top[1], 0.12) };
                    }
                }
                (Map::Cheese, _) => {
                    // os furos
                    let k = speck(x.div_euclid(31), y.div_euclid(27) + n as i32 * 40);
                    let (dx, dy) = (x.rem_euclid(31) - 15, y.rem_euclid(27) - 13);
                    let r = 3 + (k % 8) as i32;
                    if k.is_multiple_of(2) && d > r && dx * dx + dy * dy < r * r {
                        color = mix(base, th.deep, if dy < 0 { 0.34 } else { 0.22 });
                    }
                }
                (Map::Office, 0 | 1) => {
                    let wide = if n == 0 { 31 } else { 43 };
                    let (k, i) = (x.div_euclid(wide), x.rem_euclid(wide));
                    if i >= wide - 1 {
                        color = mix(base, th.deep, 0.2);
                    } else if d > 4 && i > 2 && i < wide - 4 && i % 5 < 3 && y % 7 < 4 && y < tall_px - 50 {
                        // janelas: algumas de luz acesa
                        let lamp = speck(k * 40 + i / 5, y / 7 + n as i32 * 90) % 9;
                        color = if lamp == 0 { 0xffffe2a0 } else { mix(base, if lamp < 5 { th.deep } else { th.sky[1] }, 0.2) };
                    }
                }
                (Map::Park, 0) if d > 4 && x.rem_euclid(29) % 6 < 3 && x.rem_euclid(29) > 2 && y % 8 < 4 && y < tall_px - 44 && speck(x / 6, y / 8) % 4 == 0 => color = 0xffc99a55,
                (Map::Park, 1) if d < 3 && speck(x / 2, 9) % 21 == 0 => color = 0xffffd97a,
                (Map::Office, _) if d == 3 || x % 96 >= 92 => color = mix(base, th.deep, 0.35),
                (Map::Volcano, 0) => {
                    // a lava escorre do vulcão grande
                    let off = ((x - FAR_VENT) as f32 - 9.0 * (y as f32 / 17.0).sin()).abs();
                    let run = (y - (tall_px - 190)) as f32;
                    if (x - FAR_VENT).abs() < 13 && d < 3 || (run < 74.0 && off < 2.6 - run / 40.0 && run > 0.0) {
                        color = if speck(x, y / 2) % 3 == 0 { 0xffffb43d } else { 0xffe2571d };
                    }
                }
                (Map::Desktop, _) if d < 44 => {
                    // a dobra pega luz, com o degradê pontilhado
                    let k = 1.0 - d as f32 / 44.0;
                    color = mix(base, th.sky[1], (k * 5.0 + bayer(x, y) - 0.5).round().max(0.0) / 5.0 * 0.6);
                }
                (Map::Volcano, _) if speck(x / 2, y / 5 + n as i32 * 50) % 90 == 0 && d > 8 => color = mix(base, 0xffe2571d, 0.6),
                (Map::Cave, _) => {
                    // cristais acesos
                    let k = speck(x.div_euclid(17), y.div_euclid(19) + n as i32 * 40);
                    let (dx, dy) = ((x.rem_euclid(17) - 8).abs(), y.rem_euclid(19) - 9);
                    if k % 23 == 0 && d > 6 && dx * 3 + dy.abs() < 6 {
                        color = mix(if k % 2 == 0 { 0xff4cc9d6 } else { 0xffa06be0 }, base, if dx == 0 { 0.1 } else { 0.45 });
                    }
                }
                _ => {}
            }
            c.px[(y * w + x) as usize] = mix(color, mist, fog * 0.6);
        }
    }
    trims(&mut c, map, n, base, &top);
    c
}

/// O que fica em cima da silhueta: palmeiras, pinheiros, o teto da caverna, antenas, plantas.
fn trims(c: &mut Canvas, map: Map, n: usize, base: u32, top: &impl Fn(i32) -> i32) {
    let (w, tall_px) = (c.w as i32, c.h as i32);
    let th = theme(map);
    let shade = mix(base, th.deep, 0.22);
    let mut dot = |x: i32, y: i32, color: u32| {
        if (0..w).contains(&x) && (0..tall_px).contains(&y) {
            c.px[(y * w + x) as usize] = color;
        }
    };
    match (map, n) {
        (Map::Cave, _) => {
            // estalactites do teto
            for x in 0..w {
                let long = [150.0, 96.0, 40.0][n] * waves(x as f32, n as f32 + 9.0) + 100.0 * (peaks(x, 64 + 12 * n as i32, 4.6, 40 + n as i32) - 0.5).max(0.0);
                for y in 0..long as i32 {
                    dot(x, y, if long as i32 - y < 3 { mix(base, th.sky[1], 0.4) } else { base });
                }
            }
        }
        (Map::Isles | Map::Jungle, 1 | 2) => {
            for i in 0..w / 74 {
                let x = i * 74 + (luck(i, 70 + n as i32) * 60.0) as i32;
                let (y, tall) = (top(x), 13 + 5 * n as i32);
                let lean = if luck(i, 72) > 0.5 { 1 } else { -1 };
                let tip = x + lean * tall / 5;
                for k in 0..tall {
                    (0..n as i32).for_each(|i| dot(x + lean * k / 5 + i, y - k, shade));
                }
                for k in 0..7 + 2 * n as i32 {
                    for side in [-1, 1] {
                        // folhas gordinhas
                        for i in 0..2 {
                            dot(tip + side * k, y - tall - 2 + k * k / 12 + i, shade);
                            dot(tip + side * k * 2 / 3, y - tall - 3 + k * k / 7 + i, shade);
                        }
                    }
                }
            }
        }
        (Map::Snow, 2) => {
            for i in 0..w / 21 {
                let x = i * 21 + (luck(i, 73) * 16.0) as i32;
                let (y, tall) = (top(x) + 2, 14 + (luck(i, 74) * 12.0) as i32);
                for k in 0..tall {
                    let half = k * 5 / tall + i32::from(k % 5 > 2);
                    (-half..=half).for_each(|d| dot(x + d, y - tall + k, if d < 0 && k % 5 < 2 { mix(shade, 0xffffffff, 0.45) } else { shade }));
                }
            }
        }
        (Map::Desert, 2) => {
            for i in 0..w / 97 {
                let x = i * 97 + (luck(i, 75) * 70.0) as i32;
                let y = top(x);
                for k in 0..15 {
                    dot(x, y - k, shade);
                    dot(x + 1, y - k, shade);
                }
                for k in 0..4 {
                    dot(x - 1 - k, y - 6, shade);
                    dot(x - 4, y - 6 - k, shade);
                    dot(x + 2 + k, y - 9, shade);
                    dot(x + 5, y - 9 - k, shade);
                }
            }
        }
        (Map::Moon, 1) => {
            // a base: domos, antena e luzinhas
            for (x0, r) in [(250, 15), (276, 9), (690, 12)] {
                let y0 = top(x0) + 2;
                for dy in 0..r {
                    let half = ((r * r - dy * dy) as f32).sqrt() as i32;
                    (-half..=half).for_each(|dx| dot(x0 + dx, y0 - dy, if dy == 3 && dx % 4 == 0 { 0xffffe2a0 } else if dx < -half / 2 { mix(base, th.top[0], 0.5) } else { mix(base, th.top[1], 0.3) }));
                }
                (0..8).for_each(|k| dot(x0, y0 - r - k, mix(base, th.top[0], 0.5)));
                dot(x0, y0 - r - 8, 0xffef4444);
            }
        }
        (Map::Office, 0) => {
            for i in 0..w / 31 {
                let x = i * 31 + 14;
                if luck(i, 14) > 0.6 {
                    (0..12).for_each(|k| dot(x, top(x) - k, base));
                    dot(x, top(x) - 12, 0xffef4444);
                }
            }
        }
        (Map::Office, 2) => {
            // vasos de planta e monitores atrás das divisórias
            for i in 0..w / 96 {
                let (x, y) = (i * 96 + 20, top(i * 96 + 20));
                for k in 0..11 {
                    for d in [-1, 1] {
                        dot(x + d * k / 2, y - k, 0xff4f8a63);
                        dot(x + d * k * 4 / 5, y - k * 2 / 3, 0xff3f7553);
                    }
                }
                for dy in 0..9 {
                    (0..15).for_each(|dx| dot(x + 34 + dx, y - 10 + dy, if dy % 8 == 0 || dx % 14 == 0 { th.deep } else { 0xff8fb4d9 }));
                }
            }
        }
        _ => {}
    }
}
