//! Por onde dá para andar num terreno da guerra: todo lugar onde cabe um Clawd em pé e aonde se chega
//! dali andando, caindo sem se machucar, pulando ou dando o mortal. O gerador usa isto para ligar os
//! pedaços soltos, e o jogo, para ninguém nascer preso.

use crate::war::{CLING, DT, GRAVITY, HALF, JUMP_VX, JUMP_VY, SAFE_FALL, STEP_UP, TALL};
use crate::war::{FLIP_VX, FLIP_VY};
use crate::warmap::{Land, THORN};

/// Pulos são testados a cada tantos pixels (andando se chega nos outros).
const EVERY: i32 = 3;
/// Mais alto que isso ninguém fica.
const CEILING: i32 = 24;
pub const NONE: u32 = u32::MAX;

/// Somas acumuladas: responde "tem algo neste retângulo?" na hora.
#[derive(Clone)]
struct Sums {
    w: i32,
    h: i32,
    sum: Vec<u32>,
}

impl Sums {
    fn new(land: &Land, pick: impl Fn(u8) -> bool) -> Sums {
        let (w, h) = (land.w, land.h);
        Sums { w, h, sum: vec![0; (w as usize + 1) * (h as usize + 1)] }.below(land, pick, 0)
    }

    /// As contas de novo, só da linha `from` para baixo.
    fn below(mut self, land: &Land, pick: impl Fn(u8) -> bool, from: i32) -> Sums {
        let (w, h, sum) = (self.w, self.h, &mut self.sum);
        let row = w as usize + 1;
        for y in from.clamp(0, h) as usize..h as usize {
            let mut line = 0;
            for x in 0..w as usize {
                line += u32::from(pick(land.mat(x as i32, y as i32)));
                sum[(y + 1) * row + x + 1] = sum[y * row + x + 1] + line;
            }
        }
        self
    }

    /// Alguma coisa em [x0, x1) × [y0, y1)?
    fn any(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        let (x0, x1) = (x0.clamp(0, self.w), x1.clamp(0, self.w));
        let (y0, y1) = (y0.clamp(0, self.h), y1.clamp(0, self.h));
        let at = |x: i32, y: i32| self.sum[(y * (self.w + 1) + x) as usize];
        x0 < x1 && y0 < y1 && at(x1, y1) + at(x0, y0) != at(x0, y1) + at(x1, y0)
    }
}

pub struct Paths {
    solid: Sums,
    /// Espinhos, se o mapa tiver.
    thorns: Option<Sums>,
    sea: i32,
    gravity: f32,
    /// Onde dá para ficar em pé: (x, y dos pés).
    pub spots: Vec<(i32, i32)>,
    ids: Vec<u32>,
    /// Aonde se vai de cada lugar (andando, pulando e no mortal, para a esquerda e para a direita;
    /// `NONE`: nada), e o mesmo em posições do mapa, que valem de um
    /// terreno para o outro.
    pub to: Vec<[u32; 6]>,
    cells: Vec<[u32; 6]>,
    /// O maior pedaço em que de qualquer lugar se vai a qualquer outro.
    pub free: Vec<bool>,
}

impl Paths {
    /// `gravity`: quanto da gravidade normal.
    pub fn new(land: &Land, sea: i32, gravity: f32) -> Paths {
        let has_thorns = land.has(THORN);
        let mut p = Paths {
            solid: Sums::new(land, crate::warmap::solid),
            thorns: has_thorns.then(|| Sums::new(land, |m| m == THORN)),
            sea,
            gravity: GRAVITY * gravity,
            spots: Vec::new(),
            ids: vec![NONE; (land.w * land.h) as usize],
            to: Vec::new(),
            cells: Vec::new(),
            free: Vec::new(),
        };
        p.stand(HALF + 2..p.solid.w - HALF - 2);
        p.cells = p.each(|i| p.moves(i));
        p.link();
        p
    }

    /// O mesmo terreno com alguma coisa nova no retângulo (x0, y0, x1, y1): só refaz as contas dali.
    pub fn after(&self, land: &Land, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> Paths {
        let mut p = Paths {
            solid: self.solid.clone().below(land, crate::warmap::solid, y0 - 20),
            thorns: land.has(THORN).then(|| Sums::new(land, |m| m == THORN)),
            sea: self.sea,
            gravity: self.gravity,
            spots: Vec::new(),
            ids: vec![NONE; self.ids.len()],
            to: Vec::new(),
            cells: Vec::new(),
            free: Vec::new(),
        };
        // longe dali, os lugares são os mesmos
        let (left, right) = ((x0 - 20).max(HALF + 2), (x1 + 20).min(p.solid.w - HALF - 2));
        let (a, b) = (self.spots.partition_point(|s| s.0 < left), self.spots.partition_point(|s| s.0 < right));
        self.spots[..a].iter().for_each(|s| p.add(*s));
        p.stand(left..right);
        self.spots[b..].iter().for_each(|s| p.add(*s));
        // o pulo mais longo e o mais alto que dá para sair de um lugar
        let (wide, tall) = if self.gravity < GRAVITY { (125, 130) } else { (75, 72) };
        let near = |x: i32, y: i32| x > x0 - wide && x < x1 + wide && y > y0 - 200 && y < y1 + tall;
        p.cells = p.each(|i| {
            let (x, y) = p.spots[i];
            let old = self.id(x, y);
            if old == NONE || near(x, y) { p.moves(i) } else { self.cells[old as usize] }
        });
        p.link();
        p
    }

    /// Os lugares destas colunas.
    fn stand(&mut self, columns: std::ops::Range<i32>) {
        for x in columns {
            for y in CEILING..self.sea - 3 {
                if self.support(x, y) && !self.blocked(x, y) && !self.sting(x, y) {
                    self.add((x, y));
                }
            }
        }
    }

    fn add(&mut self, (x, y): (i32, i32)) {
        self.ids[(y * self.solid.w + x) as usize] = self.spots.len() as u32;
        self.spots.push((x, y));
    }

    /// Uma conta para cada lugar, em pedaços: mapa grande tem dez mil deles.
    fn each(&self, of: impl Fn(usize) -> [u32; 6] + Sync) -> Vec<[u32; 6]> {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
        let n = self.spots.len();
        let (part, of) = (n.div_ceil(cores).max(1), &of);
        std::thread::scope(|sc| {
            let all: Vec<_> = (0..n).step_by(part).map(|a| sc.spawn(move || (a..(a + part).min(n)).map(of).collect::<Vec<_>>())).collect();
            all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
        })
    }

    fn link(&mut self) {
        self.to = self.cells.iter().map(|c| c.map(|n| if n == NONE { NONE } else { self.ids[n as usize] })).collect();
        self.free = self.biggest();
    }

    /// Posição no mapa, se dá para ficar em pé ali.
    fn cell(&self, x: i32, y: i32) -> u32 {
        if self.id(x, y) == NONE { NONE } else { (y * self.solid.w + x) as u32 }
    }

    fn blocked(&self, x: i32, y: i32) -> bool {
        self.solid.any(x - HALF, y - TALL, x + HALF + 1, y)
    }

    fn support(&self, x: i32, y: i32) -> bool {
        self.solid.any(x - HALF, y, x + HALF + 1, y + 1)
    }

    fn sting(&self, x: i32, y: i32) -> bool {
        self.thorns.as_ref().is_some_and(|t| t.any(x - HALF - 1, y - TALL - 1, x + HALF + 2, y + 1))
    }

    pub fn id(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.solid.w || y >= self.sea { NONE } else { self.ids[(y * self.solid.w + x) as usize] }
    }

    fn moves(&self, i: usize) -> [u32; 6] {
        let (x, y) = self.spots[i];
        let mut out = [NONE; 6];
        for (k, dir) in [-1, 1].into_iter().enumerate() {
            out[k] = self.walk(x, y, dir);
            if x % EVERY == 0 {
                out[2 + k] = self.leap((x as f32, y as f32), (JUMP_VX * dir as f32, -JUMP_VY));
                out[4 + k] = self.leap((x as f32, y as f32), (FLIP_VX * dir as f32, -FLIP_VY));
            }
        }
        out
    }

    /// Um pixel para o lado; na beirada, cai.
    fn walk(&self, x: i32, y: i32, dir: i32) -> u32 {
        let nx = x + dir;
        let Some(ny) = (0..=STEP_UP).map(|up| y - up).find(|&ny| !self.blocked(nx, ny)) else { return NONE };
        match (0..=STEP_UP).map(|d| ny + d).find(|&d| self.support(nx, d) && !self.blocked(nx, d)) {
            Some(d) => self.cell(nx, d),
            None => self.leap((nx as f32, ny as f32), (0.0, 0.0)),
        }
    }

    /// Onde cai quem sai de (x, y) com essa velocidade (a mesma conta do jogo). `NONE`: na água, ou se machuca.
    fn leap(&self, (mut x, mut y): (f32, f32), (mut vx, mut vy): (f32, f32)) -> u32 {
        let round = |v: f32| v.round() as i32;
        for _ in 0..400 {
            vy += self.gravity * DT;
            let steps = ((vx.abs().max(vy.abs()) * DT).ceil() as i32).max(1);
            let (sx, sy) = (vx * DT / steps as f32, vy * DT / steps as f32);
            for _ in 0..steps {
                if vx != 0.0 {
                    if self.blocked(round(x + sx), round(y)) {
                        if vy > CLING {
                            vx = 0.0;
                        }
                    } else {
                        x += sx;
                    }
                }
                let ny = y + sy;
                if vy < 0.0 {
                    if self.blocked(round(x), round(ny)) {
                        vy = 0.0;
                        break;
                    }
                    y = ny;
                    continue;
                }
                if self.blocked(round(x), round(ny)) || self.support(round(x), round(ny)) {
                    let (x, mut y) = (round(x), round(ny));
                    for _ in 0..TALL {
                        if !self.blocked(x, y) {
                            break;
                        }
                        y -= 1;
                    }
                    return if vy <= SAFE_FALL { self.cell(x, y) } else { NONE };
                }
                y = ny;
            }
            if y >= self.sea as f32 || self.sting(round(x), round(y)) {
                return NONE;
            }
        }
        NONE
    }

    fn flood(&self, from: usize, next: impl Fn(usize, &mut dyn FnMut(u32))) -> Vec<bool> {
        let mut seen = vec![false; self.spots.len()];
        let mut todo = vec![from];
        seen[from] = true;
        while let Some(i) = todo.pop() {
            next(i, &mut |n| {
                if n != NONE && !std::mem::replace(&mut seen[n as usize], true) {
                    todo.push(n as usize);
                }
            });
        }
        seen
    }

    /// Aonde dá para ir saindo do lugar `from`.
    pub fn reach(&self, from: usize) -> Vec<bool> {
        self.flood(from, |i, go| self.to[i].iter().for_each(|n| go(*n)))
    }

    /// Quantas colunas do mapa um pedaço cobre.
    pub fn width(&self, set: &[bool]) -> usize {
        let mut last = -1;
        self.spots.iter().zip(set).filter(|(s, on)| **on && std::mem::replace(&mut last, s.0) != s.0).count()
    }

    /// Trechos contínuos de chão, do mais largo para o mais estreito: as pontas (esquerda, direita).
    pub fn runs(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut run = vec![NONE; self.spots.len()];
        for (i, &(x, y)) in self.spots.iter().enumerate() {
            let before = (-STEP_UP..=STEP_UP).map(|d| self.id(x - 1, y + d)).find(|n| *n != NONE && self.to[*n as usize][1] == i as u32);
            match before.map(|n| run[n as usize]) {
                Some(r) if r != NONE => {
                    run[i] = r;
                    out[r as usize].1 = i;
                }
                _ => {
                    run[i] = out.len() as u32;
                    out.push((i, i));
                }
            }
        }
        out.sort_by_key(|&(a, b)| (self.spots[a].0 - self.spots[b].0, a));
        out
    }

    /// Só os trechos mais largos podem ser o começo do pedaço principal.
    fn biggest(&self) -> Vec<bool> {
        let mut back: Vec<Vec<u32>> = vec![Vec::new(); self.spots.len()];
        for (i, to) in self.to.iter().enumerate() {
            to.iter().filter(|n| **n != NONE).for_each(|n| back[*n as usize].push(i as u32));
        }
        let mut best = (0, vec![false; self.spots.len()]);
        for (a, _) in self.runs().into_iter().take(6) {
            if best.1[a] {
                continue;
            }
            let there = self.reach(a);
            let again = self.flood(a, |i, go| back[i].iter().for_each(|n| go(*n)));
            let both: Vec<bool> = there.iter().zip(again).map(|(a, b)| *a && b).collect();
            let wide = self.width(&both);
            if wide > best.0 {
                best = (wide, both);
            }
        }
        best.1
    }
}
