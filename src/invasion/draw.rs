//! O desenho das criaturas e dos efeitos, em pixel art (sem arquivo de imagem). Cada pecinha vira
//! uma janela do tamanho do desenho; só o corpo das criaturas pega clique (`Piece::solid`).

use super::critter::Mood;
use super::{king, Kind, Loot, PUFF_MS};
use crate::canvas::Canvas;
use crate::toys::{self, Toy};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Body(Kind, Mood),
    /// Fumacinha de quem sumiu.
    Puff,
    /// "!" antes do bote.
    Bang,
    /// "ha ha" de quem ganhou.
    Haha,
    /// O que ela roubou, em cima da cabeça (ou voando de volta).
    Loot(Loot),
    /// Vida do rei, de 0 a 100.
    Life(u8),
    /// Onde o rei vai cair.
    Shadow,
    /// O tremor do pisão.
    Ring,
    /// Bola de gosma.
    Goo,
}

/// Uma pecinha para desenhar: `x` é o meio e `y` a linha de baixo, em pixels de tela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub id: u32,
    pub what: What,
    pub x: f32,
    pub y: f32,
    /// Há quanto tempo está assim, e o relógio das animações que não param.
    pub t: u64,
    pub clock: u64,
    pub scale: f32,
    /// Recebe clique.
    pub solid: bool,
    pub flip: bool,
    /// Piscando de claro: acabou de apanhar.
    pub hurt: bool,
    /// Grudada na lateral: de que lado da janela (0: em pé).
    pub wall: i8,
    pub angry: bool,
}

/// Folga em volta do corpo, para ele esticar e pular dentro da janelinha.
const PAD: f32 = 3.0;

impl Piece {
    pub(super) fn at(id: u32, what: What, x: f32, y: f32, t: u64, scale: f32) -> Piece {
        Piece { id, what, x, y, t, clock: t, scale, solid: false, flip: false, hurt: false, wall: 0, angry: false }
    }

    /// Tamanho em pixels do sprite.
    fn size(&self) -> (f32, f32) {
        match self.what {
            What::Body(k, _) => {
                let (w, h) = k.size();
                if self.wall != 0 { (h + PAD, w + 2.0 * PAD) } else { (w + 2.0 * PAD, h + PAD) }
            }
            What::Puff => (16.0, 14.0),
            What::Bang => (3.0, 6.0),
            What::Haha => (14.0, 7.0),
            What::Loot(_) => (6.0, 6.0),
            What::Life(_) => (30.0, 4.0),
            What::Shadow => (2.0 * king::REACH, 3.0),
            What::Ring => (2.0 * king::REACH + 8.0, 9.0),
            What::Goo => (5.0, 5.0),
        }
    }

    /// Canto de cima, à esquerda, na tela.
    pub fn corner(&self) -> (i32, i32) {
        let (w, h) = self.size();
        let (w, h) = ((w * self.scale).ceil(), (h * self.scale).ceil());
        if self.wall != 0 {
            // os pés encostados na janela, do lado certo; `y` é o meio
            let base = super::Kind::Grude.size().1 * self.scale / 2.0;
            let left = if self.wall < 0 { self.x + base - w } else { self.x - base };
            // (em pé o `y` já é a linha de baixo; aqui é o alto do corpo deitado)
            let mid = self.y + super::Kind::Grude.size().0 * self.scale / 2.0;
            return (left.round() as i32, (mid - h / 2.0).round() as i32);
        }
        ((self.x - w / 2.0).round() as i32, (self.y - h).round() as i32)
    }

    pub fn draw(&self, c: &mut Canvas) {
        let (w, h) = self.size();
        let (cw, ch) = ((w * self.scale).ceil() as usize, (h * self.scale).ceil() as usize);
        if self.wall != 0 {
            // desenha em pé e deita
            let mut up = Canvas::new(ch, cw);
            self.body(&mut up, h, w);
            fit(c, cw, ch);
            for y in 0..ch {
                for x in 0..cw {
                    // pés (a linha de baixo) na coluna encostada na janela, cara para cima
                    let foot = if self.wall < 0 { cw - 1 - x } else { x };
                    c.px[y * cw + x] = up.px[(cw - 1 - foot) * ch + if self.wall < 0 { ch - 1 - y } else { y }];
                }
            }
            return;
        }
        fit(c, cw, ch);
        self.body(c, w, h);
    }

    fn body(&self, c: &mut Canvas, w: f32, h: f32) {
        let t = self.t;
        let mut p = Pen { c, s: self.scale, flip: self.flip, w, dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0, foot: h, white: self.hurt };
        match self.what {
            What::Body(kind, mood) => {
                p.dx = PAD;
                p.dy = PAD;
                let k = self.clock;
                match kind {
                    Kind::Grude => grude(&mut p, mood, t, k),
                    Kind::Zunzum => zunzum(&mut p, mood, t, k),
                    Kind::Corisco => corisco(&mut p, mood, t, k),
                    Kind::Gatuno => gatuno(&mut p, mood, t, k),
                    Kind::King => rei(&mut p, mood, t, k, self.angry),
                }
            }
            What::Puff => {
                let q = (t as f32 / PUFF_MS as f32).min(1.0);
                let r = 2.0 + 4.0 * q;
                let a = ((1.0 - q * q) * 235.0) as u32;
                for (i, (dx, dy)) in [(-1.0, -0.6), (1.0, -0.8), (-0.7, 0.8), (0.9, 0.7), (0.0, -0.1)].into_iter().enumerate() {
                    let size = if i == 4 { 4.0 } else { 3.0 } * (1.0 - 0.5 * q);
                    let col = if i % 2 == 0 { 0xf1f0fa } else { 0xc9c6dd };
                    p.rect(8.0 + dx * r - size / 2.0, 7.0 + dy * r - size / 2.0, size, size, a << 24 | col);
                }
            }
            What::Bang => {
                let jump = if t < 90 { 1.0 } else { 0.0 };
                p.rect(0.0, 0.0 + jump, 3.0, 5.0, DARK);
                p.rect(1.0, 1.0 + jump, 1.0, 2.0, RED);
                p.rect(1.0, 3.6 + jump, 1.0, 1.0, RED);
            }
            What::Haha => {
                let beat = (t / 180).is_multiple_of(2) as u8 as f32;
                for (i, x) in [0.0, 7.5].into_iter().enumerate() {
                    let y = if i == 0 { beat } else { 1.0 - beat };
                    ha(&mut p, x, 1.0 + y);
                }
            }
            What::Loot(loot) => self.loot(&mut p, loot),
            What::Life(left) => {
                p.rect(0.0, 0.0, 30.0, 4.0, 0xe0201a2e);
                let color = if left > 50 { 0xff6bd66b } else if left > 25 { 0xffffd166 } else { 0xffef4444 };
                p.rect(1.0, 1.0, 28.0 * left as f32 / 100.0, 2.0, color);
                // risquinhos: barra de chefe
                for i in 1..4 {
                    p.rect(1.0 + 7.0 * i as f32, 1.0, 0.4, 2.0, 0xe0201a2e);
                }
            }
            What::Shadow => {
                // cresce e pisca mais rápido conforme ele cai
                let q = (t as f32 / 1500.0).min(1.0);
                let on = !(t / if q > 0.6 { 80 } else { 160 }).is_multiple_of(2);
                let half = king::REACH * (0.35 + 0.65 * q);
                let mid = king::REACH;
                p.rect(mid - half, 1.0, 2.0 * half, 2.0, if on { 0xb0ef4444 } else { 0x70ef4444 });
                p.rect(mid - half, 0.0, 3.0, 3.0, 0xe0ef4444);
                p.rect(mid + half - 3.0, 0.0, 3.0, 3.0, 0xe0ef4444);
            }
            What::Ring => {
                let q = (t as f32 / king::RING_MS as f32).min(1.0);
                let mid = king::REACH + 4.0;
                let a = (((1.0 - q) * 240.0) as u32) << 24;
                for side in [-1.0, 1.0] {
                    for (k, tall) in [(1.0, 7.0), (0.78, 4.5), (0.55, 2.5)] {
                        let x = mid + side * king::REACH * q * k;
                        let tall = tall * (1.0 - 0.6 * q);
                        p.rect(x - 1.5, 9.0 - tall, 3.0, tall, a | 0xe8e4f5);
                    }
                }
            }
            What::Goo => {
                let fat = if (self.clock / 90).is_multiple_of(2) { 0.5 } else { 0.0 };
                p.rect(1.0 - fat, 0.5, 3.0 + 2.0 * fat, 4.0, GREEN);
                p.rect(0.5, 1.0 + fat, 4.0, 3.0 - fat, GREEN);
                p.rect(1.5, 1.2, 1.0, 1.0, 0xffc9f5b0);
            }
        }
    }

    /// Igualzinho ao que fica na tela e na coleção.
    fn loot(&self, p: &mut Pen, loot: Loot) {
        let kind = match loot {
            Loot::Item(i) => toys::Kind::Item(i),
            Loot::Cookie(_) | Loot::Snack => toys::Kind::Cookie,
        };
        let mut small = Canvas::new(1, 1);
        Toy::new(kind, 0.0, 0.0, self.scale, 0).draw(&mut small);
        p.c.draw_over(&small, ((p.c.w - small.w.min(p.c.w)) / 2) as i32, 0);
    }
}

/// Quase branco, mas ainda dá para ver a cara.
fn pale(c: u32) -> u32 {
    let up = |k: u32| (k + 3 * 255) / 4;
    c & 0xff000000 | up(c >> 16 & 255) << 16 | up(c >> 8 & 255) << 8 | up(c & 255)
}

fn fit(c: &mut Canvas, w: usize, h: usize) {
    if c.w != w || c.h != h {
        c.resize(w, h);
    } else {
        c.clear();
    }
}

const DARK: u32 = 0xff1f1b2e;
const WHITE: u32 = 0xfffbfaff;
const RED: u32 = 0xffef4444;
const GREEN: u32 = 0xff57b84a;
const GREEN_DARK: u32 = 0xff3c8f3a;
const GREEN_LIGHT: u32 = 0xff8fdc6f;
const KING: u32 = 0xff3f9f6e;
const KING_DARK: u32 = 0xff2b7452;
const GOLD: u32 = 0xfff2b92e;

/// Lápis em pixels do sprite, com espelho e um amassadinho em volta dos pés.
struct Pen<'a> {
    c: &'a mut Canvas,
    s: f32,
    flip: bool,
    w: f32,
    dx: f32,
    dy: f32,
    sx: f32,
    sy: f32,
    foot: f32,
    white: bool,
}

impl Pen<'_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let mid = self.w / 2.0;
        let (mut x0, mut x1) = (mid + (x + self.dx - mid) * self.sx, mid + (x + w + self.dx - mid) * self.sx);
        let (y0, y1) = (self.foot + (y + self.dy - self.foot) * self.sy, self.foot + (y + h + self.dy - self.foot) * self.sy);
        if self.flip {
            (x0, x1) = (self.w - x1, self.w - x0);
        }
        let color = if self.white { pale(color) } else { color };
        let r = |v: f32| (v * self.s).round() as i32;
        self.c.fill(r(x0), r(y0), r(x1), r(y1), color);
    }

    /// Um desenho em letras: cada uma é um pixel da cor que `pal` diz.
    fn map(&mut self, rows: &[&str], y: f32, pal: impl Fn(u8) -> u32) {
        for (j, row) in rows.iter().enumerate() {
            let b = row.as_bytes();
            let mut i = 0;
            while i < b.len() {
                let run = b[i..].iter().take_while(|&&k| k == b[i]).count();
                if b[i] != b'.' {
                    self.rect(i as f32, y + j as f32, run as f32, 1.0, pal(b[i]));
                }
                i += run;
            }
        }
    }

    /// Estica e amassa em volta dos pés.
    fn squash(&mut self, sx: f32, sy: f32) {
        self.sx = sx;
        self.sy = sy;
    }
}

/// Subindo de dentro da barra de tarefas: o quanto ainda falta aparecer (em pixels do sprite).
fn rise(mood: Mood, t: u64, h: f32) -> f32 {
    if mood == Mood::Rise { h * (1.0 - (t as f32 / 400.0).min(1.0)) } else { 0.0 }
}

fn wave(clock: u64, period: f32) -> f32 {
    (clock as f32 / period * std::f32::consts::TAU).sin()
}

fn blink(clock: u64) -> bool {
    clock % 3100 < 130
}

/// "ha", em letrinhas de 5 pixels.
fn ha(p: &mut Pen, x: f32, y: f32) {
    for (dx, dy) in [(-0.5, 0.0), (0.5, 0.0), (0.0, -0.5), (0.0, 0.5)] {
        ha_in(p, x + dx, y + dy, DARK);
    }
    ha_in(p, x, y, WHITE);
}

fn ha_in(p: &mut Pen, x: f32, y: f32, c: u32) {
    p.rect(x, y, 1.0, 5.0, c);
    p.rect(x + 1.0, y + 2.0, 1.0, 1.0, c);
    p.rect(x + 2.0, y + 2.0, 1.0, 3.0, c);
    p.rect(x + 4.0, y + 2.0, 2.0, 1.0, c);
    p.rect(x + 3.6, y + 3.0, 1.0, 2.0, c);
    p.rect(x + 5.4, y + 2.0, 1.0, 3.0, c);
    p.rect(x + 4.0, y + 4.4, 2.0, 0.6, c);
}

/* ---------- Grude ---------- */

fn grude(p: &mut Pen, mood: Mood, t: u64, clock: u64) {
    p.dy += rise(mood, t, 9.0);
    let w = wave(clock, 620.0);
    match mood {
        Mood::Walk | Mood::Climb => {
            // arrasta-se esticando e encolhendo
            let q = wave(clock, 420.0);
            p.squash(1.0 + 0.12 * q, 1.0 - 0.12 * q);
        }
        Mood::Aim => {
            let q = (t as f32 / 200.0).min(1.0);
            p.squash(1.0 + 0.25 * q, 1.0 - 0.38 * q);
        }
        Mood::Jump => p.squash(0.86, 1.16),
        Mood::Daze => p.squash(1.12, 0.84),
        Mood::Laugh => p.squash(1.0, 1.0 + 0.12 * wave(clock, 240.0)),
        _ => p.squash(1.0 - 0.03 * w, 1.0 + 0.04 * w),
    }
    p.map(
        &[
            "......ll...",
            ".....l.....",
            "...ggggg...",
            "..hgggggg..",
            ".hggggggGg.",
            ".hggggggGg.",
            ".gggggggGg.",
            "ggggggggGgg",
            "GGgGGgggGGG",
        ],
        0.0,
        |k| match k {
            b'l' => GREEN_LIGHT,
            b'h' => GREEN_LIGHT,
            b'G' => GREEN_DARK,
            _ => GREEN,
        },
    );
    // o olhão
    match mood {
        Mood::Daze => {
            for i in 0..3 {
                p.rect(4.0 + i as f32, 3.0 + i as f32, 1.0, 1.0, DARK);
                p.rect(6.0 - i as f32, 3.0 + i as f32, 1.0, 1.0, DARK);
            }
        }
        Mood::Laugh => {
            p.rect(4.0, 4.0, 4.0, 1.0, DARK);
            p.rect(3.6, 5.0, 1.0, 1.0, DARK);
            p.rect(7.4, 5.0, 1.0, 1.0, DARK);
        }
        _ if blink(clock) => p.rect(4.0, 4.5, 4.0, 1.0, GREEN_DARK),
        _ => {
            p.rect(4.0, 3.0, 4.0, 3.0, WHITE);
            let y = if mood == Mood::Climb { 3.0 } else { 3.6 };
            p.rect(6.0, y, 1.6, 2.0, DARK);
        }
    }
    let open = matches!(mood, Mood::Jump | Mood::Laugh | Mood::Aim);
    p.rect(4.0, 6.8, 3.6, if open { 1.6 } else { 0.7 }, DARK);
    if open {
        p.rect(4.6, 6.8, 0.8, 0.7, WHITE);
        p.rect(6.4, 6.8, 0.8, 0.7, WHITE);
    }
}

/* ---------- Zunzum ---------- */

fn zunzum(p: &mut Pen, mood: Mood, t: u64, clock: u64) {
    let up: [&str; 9] = [
        "v.............v",
        "vv..p.....p..vv",
        "vvv.pp...pp.vvv",
        "Vvv.ppppppp.vvV",
        ".VvvpppppppvvV.",
        "..VvpppppppvV..",
        "....ppppppp....",
        ".....ppppp.....",
        "......P.P......",
    ];
    let down: [&str; 9] = [
        "...............",
        "....p.....p....",
        "....pp...pp....",
        "....ppppppp....",
        "..vvpppppppvv..",
        ".vvvpppppppvvv.",
        "vvV.ppppppp.Vvv",
        "vV...ppppp...Vv",
        "V.....P.P.....V",
    ];
    let glide: [&str; 9] = [
        "...............",
        "....p.....p....",
        "....pp...pp....",
        "vv..ppppppp..vv",
        "vvvvpppppppvvvv",
        ".VvvpppppppvvV.",
        "..V.ppppppp.V..",
        ".....ppppp.....",
        "......P.P......",
    ];
    let beat = match mood {
        Mood::Dive => 2,
        Mood::Aim => (t / 45 % 2) as usize,
        Mood::Daze => (clock / 200 % 2) as usize,
        _ => (clock / 95 % 2) as usize,
    };
    if mood == Mood::Laugh {
        p.dy += 0.6 * wave(clock, 220.0);
    }
    p.map([&up, &down, &glide][beat], 0.0, |k| match k {
        b'v' => 0xffb18cf0,
        b'V' => 0xff7c55c4,
        b'P' => 0xff5e3aa3,
        _ => 0xff8a5cd6,
    });
    match mood {
        Mood::Daze => {
            for x in [5.0, 8.0] {
                p.rect(x, 4.0, 2.0, 0.7, DARK);
                p.rect(x + 0.7, 3.4, 0.7, 2.0, DARK);
            }
        }
        Mood::Laugh => {
            p.rect(5.0, 4.0, 2.0, 0.8, DARK);
            p.rect(8.0, 4.0, 2.0, 0.8, DARK);
        }
        _ => {
            let c = if matches!(mood, Mood::Aim | Mood::Dive) { 0xffff5a4f } else { 0xffffe06b };
            p.rect(5.0, 3.6, 2.0, 1.8, c);
            p.rect(8.0, 3.6, 2.0, 1.8, c);
            p.rect(6.0, 4.0, 0.9, 1.2, DARK);
            p.rect(9.0, 4.0, 0.9, 1.2, DARK);
        }
    }
    p.rect(5.6, 6.2, 3.8, 0.8, DARK);
    p.rect(6.0, 6.2, 0.7, 1.4, WHITE);
    p.rect(8.3, 6.2, 0.7, 1.4, WHITE);
}

/* ---------- Corisco ---------- */

fn corisco(p: &mut Pen, mood: Mood, t: u64, clock: u64) {
    p.dy += rise(mood, t, 11.0);
    let running = matches!(mood, Mood::Walk | Mood::Aim | Mood::Bolt);
    let step = if running { (clock / 55 % 4) as usize } else { 0 };
    let bob = if running && step % 2 == 1 { -0.6 } else { 0.0 };
    match mood {
        Mood::Walk => p.dx += 0.6,
        Mood::Daze => p.squash(1.0 + 0.05 * wave(clock, 260.0), 1.0 - 0.08 * wave(clock, 260.0)),
        Mood::Laugh => p.squash(1.0, 1.0 + 0.1 * wave(clock, 220.0)),
        _ => {}
    }
    // pernas compridas, em roda quando corre
    let leg = 0xff14697a;
    let feet: [(f32, f32, f32, f32); 2] = match step {
        _ if !running => [(3.0, 2.0, 3.0, 1.0), (7.0, 2.0, 7.0, 1.0)],
        0 => [(1.6, 1.0, 1.0, 1.0), (8.6, 1.0, 9.0, 1.0)],
        1 => [(3.4, 2.0, 3.4, 1.0), (6.4, 1.0, 7.0, 0.8)],
        2 => [(6.6, 1.2, 7.4, 1.0), (3.6, 1.2, 2.8, 1.0)],
        _ => [(6.0, 2.0, 6.0, 1.0), (3.0, 1.0, 2.2, 0.8)],
    };
    for (x, len, fx, fh) in feet {
        p.rect(x, 8.0, 1.2, len, leg);
        p.rect(fx, 8.0 + len - 0.2, 2.4, fh + 0.2, 0xffd94f8a);
    }
    p.dy += bob;
    p.map(
        &[
            "..y.........",
            ".yy..ccccc..",
            "yyy.ccccccc.",
            ".yycccccccc.",
            "yyccccccccc.",
            ".yccccccccc.",
            "..CcccccccC.",
            "...CCccccC..",
        ],
        0.0,
        |k| match k {
            b'y' => 0xffffd23f,
            b'C' => 0xff1c8a9e,
            _ => 0xff2fb5c9,
        },
    );
    match mood {
        Mood::Daze => {
            // sem fôlego: olhinhos fechados, língua de fora
            p.rect(6.0, 3.6, 1.8, 0.7, DARK);
            p.rect(9.0, 3.6, 1.8, 0.7, DARK);
            p.rect(7.4, 5.4, 2.6, 1.0, DARK);
            p.rect(8.4, 6.0, 1.3, 1.4, 0xffff8fa3);
        }
        Mood::Laugh => {
            p.rect(6.0, 3.2, 1.8, 0.8, DARK);
            p.rect(9.0, 3.2, 1.8, 0.8, DARK);
            p.rect(6.6, 4.8, 3.6, 1.8, DARK);
        }
        _ => {
            p.rect(6.0, 2.4, 2.0, 2.4, WHITE);
            p.rect(9.0, 2.4, 2.0, 2.4, WHITE);
            p.rect(7.0, 3.0, 1.0, 1.6, DARK);
            p.rect(10.0, 3.0, 1.0, 1.6, DARK);
            // sobrancelha de quem vai atropelar
            p.rect(6.0, 1.8, 2.0, 0.8, DARK);
            p.rect(9.0, 1.8, 2.0, 0.8, DARK);
            p.rect(7.2, 5.6, 3.0, 0.8, DARK);
        }
    }
}

/* ---------- Gatuno ---------- */

fn gatuno(p: &mut Pen, mood: Mood, t: u64, clock: u64) {
    p.dy += rise(mood, t, 11.0);
    let walking = matches!(mood, Mood::Walk | Mood::Bolt);
    let step = walking && (clock / if mood == Mood::Bolt { 70 } else { 130 }).is_multiple_of(2);
    let (fur, fur_dark) = (0xff7d7f95, 0xff56586e);
    // rabo listrado atrás
    let wag = 0.8 * wave(clock, 500.0);
    for i in 0..4 {
        p.rect(-1.6 + 0.5 * i as f32, 4.4 + wag * (3 - i) as f32 / 3.0 + i as f32 * 0.8, 1.6, 1.4, if i % 2 == 0 { DARK } else { fur });
    }
    if mood == Mood::Laugh {
        p.dy += (0.8 * wave(clock, 220.0)).min(0.0);
    }
    p.rect(if step { 2.0 } else { 3.0 }, 9.6, 1.6, 1.4, fur_dark);
    p.rect(if step { 8.0 } else { 6.6 }, 9.6, 1.6, 1.4, fur_dark);
    p.map(
        &[
            ".ff.....ff.",
            ".fpf...fpf.",
            ".fffffffff.",
            ".wwfffffww.",
            ".kkkkkkkkk.",
            ".kkkkkkkkk.",
            ".fffwwwfff.",
            "..ssssssss.",
            "..tttttttt.",
            "..ssssssss.",
        ],
        0.0,
        |k| match k {
            b'p' => 0xffe8a3b8,
            b'k' => DARK,
            b'w' => 0xffd9dae6,
            b's' => 0xfff1f0f7,
            b't' => 0xffc2374a,
            _ => fur,
        },
    );
    match mood {
        Mood::Daze => {
            p.rect(3.0, 4.8, 1.8, 0.7, WHITE);
            p.rect(7.0, 4.8, 1.8, 0.7, WHITE);
        }
        Mood::Laugh | Mood::Bolt => {
            p.rect(3.0, 4.2, 1.8, 0.8, WHITE);
            p.rect(7.0, 4.2, 1.8, 0.8, WHITE);
        }
        _ => {
            p.rect(3.0, 4.2, 2.0, 1.6, WHITE);
            p.rect(7.0, 4.2, 2.0, 1.6, WHITE);
            // olhando para os lados, de fininho
            let look = if (clock / 500).is_multiple_of(2) { 1.0 } else { 0.2 };
            p.rect(3.0 + look, 4.5, 0.9, 1.3, DARK);
            p.rect(7.0 + look, 4.5, 0.9, 1.3, DARK);
        }
    }
    p.rect(5.4, 6.0, 1.2, 0.9, DARK);
    if mood == Mood::Bolt {
        // braços para cima segurando o que pegou
        p.rect(0.4, 1.0, 1.2, 6.4, fur);
        p.rect(9.6, 1.0, 1.2, 6.4, fur);
    }
}

/* ---------- Rei Grude ---------- */

fn rei(p: &mut Pen, mood: Mood, t: u64, clock: u64, angry: bool) {
    let mut puffed = 0.0;
    match mood {
        Mood::Walk => {
            let q = wave(t, 460.0);
            p.squash(1.0 + 0.06 * q, 1.0 - 0.09 * q);
            p.dy -= (-q).max(0.0) * 1.6;
        }
        Mood::Aim => {
            // agacha cada vez mais, tremendo
            let q = (t as f32 / 500.0).min(1.0);
            p.squash(1.0 + 0.1 * q, 1.0 - 0.3 * q);
            p.dx += if (t / 45).is_multiple_of(2) { 0.4 } else { -0.4 };
            puffed = q;
        }
        Mood::Jump => p.squash(0.93, 1.07),
        Mood::Daze => {
            let q = (t as f32 / 260.0).min(1.0);
            p.squash(1.1 - 0.06 * q, 0.68 + 0.24 * q + 0.03 * wave(clock, 500.0));
        }
        Mood::Laugh => p.squash(1.0, 1.0 + 0.07 * wave(clock, 260.0)),
        _ => {}
    }
    let (body, dark) = if angry { (0xffb53a63, 0xff842646) } else { (KING, KING_DARK) };
    p.map(
        &[
            "........y....y....y.......",
            "........yy..yyy..yy.......",
            "........yyyyyyyyyyy.......",
            "........yryybbyyryy.......",
            "........YYYYYYYYYYY.......",
            "......gggggggggggggg......",
            "....gggggggggggggggggg....",
            "...hhgggggggggggggggggg...",
            "..hhggggggggggggggggggGg..",
            "..hggggggggggggggggggGGg..",
            ".hgggggggggggggggggggGGgg.",
            ".hggggggggggggggggggggGgg.",
            ".gggggggggggggggggggggGgg.",
            ".gggggggggggggggggggggGgg.",
            ".gggggggggggggggggggggGgg.",
            "gggggggggggggggggggggGGggg",
            "gggggggggggggggggggggGGggg",
            "gggggggggggggggggggggGGggg",
            "ggggggggggggggggggggGGgggg",
            "GgggGGggggggggGGgggGGGgggG",
            "GG.GGGG.GGGgGGGGG.GGGG.GGG",
        ],
        0.0,
        |k| match k {
            b'y' => GOLD,
            b'Y' => 0xffc48a1c,
            b'r' => RED,
            b'b' => 0xff5b8def,
            b'h' => if angry { 0xfff08aa6 } else { 0xff7fd6a2 },
            b'G' => dark,
            _ => body,
        },
    );
    // olhos com sobrancelha de mandão
    let look = 1.0;
    match mood {
        Mood::Daze if t < 1100 => {
            for x in [7.0, 15.0] {
                p.rect(x, 10.0, 4.0, 0.9, DARK);
                p.rect(x + 1.5, 8.6, 0.9, 3.8, DARK);
            }
        }
        Mood::Laugh => {
            for x in [7.0, 15.0] {
                p.rect(x, 9.6, 4.0, 1.0, DARK);
                p.rect(x - 0.6, 10.4, 1.0, 1.0, DARK);
                p.rect(x + 3.6, 10.4, 1.0, 1.0, DARK);
            }
        }
        _ if blink(clock) => {
            p.rect(7.0, 10.6, 4.0, 0.9, dark);
            p.rect(15.0, 10.6, 4.0, 0.9, dark);
        }
        _ => {
            for x in [7.0, 15.0] {
                p.rect(x, 9.0, 4.0, 4.0, WHITE);
                p.rect(x + 1.0 + look, 10.2, 1.8, 2.4, DARK);
            }
        }
    }
    if mood != Mood::Laugh && !(mood == Mood::Daze && t < 1100) {
        p.rect(6.4, 8.0, 3.0, 1.2, DARK);
        p.rect(9.0, 8.7, 2.6, 1.2, DARK);
        p.rect(16.6, 8.0, 3.0, 1.2, DARK);
        p.rect(14.4, 8.7, 2.6, 1.2, DARK);
    }
    // bocão com dois dentes; prestes a atacar, incha as bochechas
    let tall = match mood {
        Mood::Aim => 1.2,
        Mood::Jump | Mood::Laugh => 4.0,
        _ => 2.4,
    };
    p.rect(8.0, 14.6, 10.0, tall, DARK);
    if tall > 2.0 {
        p.rect(9.0, 14.6, 1.6, 1.4, WHITE);
        p.rect(15.4, 14.6, 1.6, 1.4, WHITE);
        if tall > 3.0 {
            p.rect(10.6, 17.2, 4.8, 1.4, 0xffd9536a);
        }
    }
    if puffed > 0.3 {
        p.rect(4.4, 13.6, 2.6, 2.4, 0x90ff8f8f);
        p.rect(19.0, 13.6, 2.6, 2.4, 0x90ff8f8f);
    }
}
