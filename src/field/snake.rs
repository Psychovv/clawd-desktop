//! A cobra gigante da Selva: a que corre pelas grutas e a que se ergue lá no fundo, abrindo o capelo a
//! cada vez que passa.

use super::ghost::oval;
use super::omen::{write, Pose};
use super::scene::bayer;
use super::mix;
use crate::canvas::Canvas;
use crate::war::boss::Act;
use crate::war::{Boss, Fighter, Shell, War, LONG};
use crate::warmap::Land;

const GREEN: [u32; 6] = [0xff071f22, 0xff0d3b36, 0xff17604a, 0xff2f8f4e, 0xff74c653, 0xffd2f58a];
const RED: [u32; 6] = [0xff16060f, 0xff380c1c, 0xff6b1526, 0xffa8262c, 0xffdf5230, 0xffffa14a];
const BONE: [u32; 5] = [0xff4a2f22, 0xff7d5836, 0xffb68a50, 0xffe2c07c, 0xfffff0c0];
const GOLD: [u32; 5] = [0xff5a3208, 0xffa8640e, 0xffe8a020, 0xffffd34d, 0xfffff3b0];
const EYE: [u32; 4] = [0xffc22a14, 0xffff6a1a, 0xffffb92e, 0xfffff08a];
const INK: u32 = 0xff050d12;
/// A cor do ar entre a do fundo e a gente.
const HAZE: u32 = 0xff5f9f8a;
/// O quadro em volta da cara da do fundo, em caras: esquerda, direita, cima e baixo.
pub(super) const ROOM: [f32; 4] = [2.4, 2.4, 1.25, 4.9];
/// Grossura do corpo e tamanho da cabeça da que passa, em pixels.
const GIRTH: f32 = 13.0;
const HEAD: f32 = 20.0;

type Dot = (f32, f32);

/// O tom `k` (0..1) da paleta, pontilhado na passagem de um para o outro.
fn tone(pal: &[u32], k: f32, grain: f32) -> u32 {
    let n = pal.len() as f32;
    pal[(k.clamp(0.0, 0.999) * n + (grain - 0.5) * 0.8).floor().clamp(0.0, n - 1.0) as usize]
}

/// Escamas de tamanho `s`: claras no miolo, escuras na beirada.
fn scales(a: f32, b: f32, s: f32) -> f32 {
    let (p, q) = (((a + b) / s).rem_euclid(1.0), ((a - b) / s).rem_euclid(1.0));
    1.35 - (p - 0.5).abs().max((q - 0.5).abs()) * 2.0 - (p + q) * 0.35
}

/// Curva suave que passa pelos pontos.
fn smooth(v: f32, dots: &[Dot]) -> f32 {
    let i = dots.partition_point(|d| d.0 < v).clamp(1, dots.len() - 1);
    let ((a, x), (b, y)) = (dots[i - 1], dots[i]);
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    x + (y - x) * t * t * (3.0 - 2.0 * t)
}

/// (x, y) está dentro do polígono?
fn within(shape: &[Dot], x: f32, y: f32) -> bool {
    let mut last = shape[shape.len() - 1];
    let mut inside = false;
    for &(bx, by) in shape {
        let (ax, ay) = last;
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            inside = !inside;
        }
        last = (bx, by);
    }
    inside
}

/// Passa a tinta em volta do desenho, menos no que `spare` mandar.
fn outline(px: &mut [u32], w: usize, spare: impl Fn(usize, u32) -> bool) {
    let full: Vec<bool> = px.iter().map(|p| *p != 0).collect();
    let h = px.len() / w;
    for (i, p) in px.iter_mut().enumerate().filter(|(i, _)| full[*i]) {
        let (x, y) = (i % w, i / w);
        let edge = x > 0 && !full[i - 1] || x + 1 < w && !full[i + 1] || y > 0 && !full[i - w] || y + 1 < h && !full[i + w];
        if edge && !spare(i, *p) {
            *p = INK;
        }
    }
}

/// A do fundo: de pé, com o número na barriga.
pub(super) fn hood(pose: &Pose, size: f32) -> Canvas {
    let r = pose.r as f32;
    let (w, h) = (((ROOM[0] + ROOM[1]) * r) as usize, ((ROOM[2] + ROOM[3]) * r) as usize);
    let mut c = Canvas::new(w, h);
    let haze = (0.62 * (0.87 - size)).clamp(0.0, 0.4);
    let beat = pose.beat as usize;
    let look = Look {
        open: if pose.wild { [0.55, 1.0, 1.0, 0.85][beat % 4] } else { 0.0 },
        spread: ((size - 0.31) / 0.56 * 0.88 + 0.12).clamp(0.1, 1.05),
        tongue: if pose.wild && beat % 4 < 2 || pose.left % 2 == 1 { 0.9 } else { 0.0 },
        eyes: pose.look as f32,
        blink: pose.blink,
        thin: 1.0 / r,
    };
    let mut glow = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / r - ROOM[0], (y as f32 + 0.5) / r - ROOM[2]);
            if let Some((color, lit)) = front(u, v, &look, bayer(x as i32, y as i32)) {
                (c.px[y * w + x], glow[y * w + x]) = (color, lit);
            }
        }
    }
    outline(&mut c.px, w, |_, _| false);
    for (p, lit) in c.px.iter_mut().zip(&glow).filter(|(p, _)| **p != 0) {
        *p = mix(*p, HAZE, if *lit { haze * 0.2 } else { haze });
    }
    let at = |u: f32, v: f32| (((u + ROOM[0]) * r) as i32, ((v + ROOM[2]) * r) as i32);
    if pose.left > 0 {
        let (x, y) = at(0.0, 1.62);
        write(&mut c, &pose.left.to_string(), x, y, ((r * 0.16) as i32).max(2), 0xffffffff);
    }
    if pose.wild {
        let (x, y) = at(0.0, 1.7);
        write(&mut c, "SSSS!", x + (beat % 3) as i32 - 1, y, ((r * 0.075) as i32).max(2), 0xffd2f58a);
    }
    c
}

/// A pose da que está de frente.
struct Look {
    /// A boca, de 0 a 1.
    open: f32,
    /// O capelo, de 0 a 1.
    spread: f32,
    tongue: f32,
    eyes: f32,
    blink: bool,
    /// Quanto é um pixel, em caras.
    thin: f32,
}

/// Ela de frente no ponto (u, v), com a cabeça de -1 a 1. A cor e se ela brilha no escuro.
fn front(u: f32, v: f32, p: &Look, g: f32) -> Option<(u32, bool)> {
    let (au, left, op) = (u.abs(), if u < 0.0 { 0.12 } else { 0.0 }, p.open);
    let drop = 0.42 * op;
    let mut out = None;
    // o capelo aberto, preso na nuca
    let neck = 0.60 + 0.09 * (v - 1.4).clamp(0.0, 4.0);
    let fan = smooth(v, &[(-0.60, 0.0), (-0.2, 0.42), (0.25, 0.98), (0.7, 1.42), (1.2, 1.60), (1.7, 1.28), (2.3, 0.55), (3.0, 0.0)]) * p.spread;
    let wide = neck + fan;
    let k = au / wide;
    if v > -0.55 && k < 1.0 {
        let rim = (1.0 - 0.26 / wide).max(0.55);
        let scale = scales(u, v, 0.17);
        let turn = ((k - rim) / (1.0 - rim)).clamp(0.0, 1.0);
        let mut color = tone(&GREEN, 0.42 + left + 0.20 * scale - 0.28 * turn * turn, g);
        if k < rim && fan > 0.1 {
            let q = au / (wide * rim);
            // as nervuras saem da nuca
            let rib = ((au.atan2(v + 1.6) * 15.0).rem_euclid(1.0) - 0.5).abs() * 2.0;
            color = tone(&RED, 0.10 + 0.62 * q.powf(1.8) + 0.14 * (rib - 0.5) + left * 0.6 - 0.18 * (0.5 - v).clamp(0.0, 1.0), g);
            if q > 0.93 {
                color = tone(&GOLD, 0.55 + left + 0.2 * scale, g);
            }
            if p.spread > 0.4 {
                // a marca do capelo: um olho falso de cada lado
                let (du, dv) = ((au - 1.17 * p.spread) / (0.33 * p.spread), (v - 1.12) / 0.46);
                let e = du * du + dv * dv;
                if du.abs() < 0.2 * (1.0 - dv.abs() / 0.8) && dv.abs() < 0.62 {
                    color = tone(&RED, 0.8 - 0.2 * dv.abs(), g);
                } else if e < 0.52 {
                    color = INK;
                } else if e < 1.0 {
                    color = tone(&GOLD, 0.75 - 0.45 * e + left, g);
                }
            }
        }
        // as placas da barriga
        let belly = (neck * 0.80).min(0.52 + 0.08 * (v - 1.4).clamp(0.0, 4.0));
        if au < belly && v > 0.2 {
            let kb = au / belly;
            let band = ((v + 0.16 * kb * kb) * 4.4).rem_euclid(1.0);
            let dark = if band < 0.2 { 0.42 } else { 0.0 } + 0.12 * band + 0.38 * (0.95 - v).clamp(0.0, 0.6);
            color = if kb > 0.9 { INK } else { tone(&BONE, 0.93 - 0.62 * kb * kb - dark + left, g) };
        }
        out = Some((if k > 1.0 - 0.058 / wide { INK } else { color }, false));
    }
    if v > 2.2 || au > 1.3 {
        return out;
    }
    // a mandíbula
    let wj = 1.0 + 0.22 * op;
    let chin = [(-0.66 * wj, 0.05), (-0.60 * wj, 0.45 + drop * 0.6), (-0.36 * wj, 0.76 + drop), (0.0, 0.86 + drop), (0.36 * wj, 0.76 + drop), (0.60 * wj, 0.45 + drop * 0.6), (0.66 * wj, 0.05)];
    if within(&chin, u, v) {
        let side = au > 0.46 * wj - 0.12 * (v - 0.4 - drop).clamp(0.0, 1.0);
        out = Some((if side { tone(&GREEN, 0.42 + left + 0.15 * scales(u, v, 0.17), g) } else { tone(&BONE, 0.72 - 0.5 * au - 0.25 * (v - 0.5 - drop).clamp(0.0, 1.0) + left, g) }, false));
    }
    if op > 0.05 {
        let low = drop * 0.95;
        let mouth = [(-0.70, 0.16), (-0.62, 0.44 + drop * 0.6), (-0.36, 0.64 + low), (0.0, 0.72 + low), (0.36, 0.64 + low), (0.62, 0.44 + drop * 0.6), (0.70, 0.16)];
        if within(&mouth, u, v) {
            let tongue = oval(u, v, 0.0, 0.62 + drop, 0.30, 0.26);
            let tooth = (au - 0.2).abs() < 0.045 && v > 0.46 + low && v < 0.66 + drop;
            out = Some((if tooth { BONE[4] } else if tongue && au < 0.025 { RED[2] } else if tongue { tone(&RED, 0.72 - 0.8 * au + left, g) } else { tone(&RED, 0.10 + 0.35 * ((v - 0.2) / (0.5 + drop)).clamp(0.0, 1.0), g) }, false));
        }
    }
    // a cabeça
    let half = smooth(v, &[(-0.98, 0.0), (-0.86, 0.40), (-0.45, 0.70), (-0.05, 0.86), (0.2, 0.80), (0.44, 0.52), (0.62, 0.30)]);
    let lip = 0.60 - 0.30 * op;
    let head = v > -0.98 && v < lip && au < half;
    if head {
        let kh = au / half.max(0.01);
        let round = (1.0 - kh * kh).max(0.0).sqrt();
        let mut lit = 0.24 + 0.42 * round * (1.0 - 0.30 * (v + 0.2).clamp(0.0, 1.0)) + left * 1.3 - 0.10 * v;
        if v < 0.1 {
            lit += 0.16 * (scales(u, v, 0.19) - 0.45);
        }
        if v > -0.8 && v < 0.25 {
            // o sulco entre as placas
            lit -= 0.20 * (-((au - 0.30 - 0.10 * (v + 0.4)) / 0.055).powi(2)).exp();
        }
        // a lança da testa
        let spear = v < -0.12 && v > -0.93 && au < 0.17 + 0.10 * ((v + 0.55) * 2.4).cos() && au < 0.05 + 0.09 * (v + 0.93);
        out = Some((if spear { tone(&GOLD, 0.70 - 0.3 * (v + 0.5) + left, g) } else if kh > 0.94 { INK } else { tone(&GREEN, lit, g) }, false));
    }
    if op <= 0.05 {
        let line = 0.44 - 0.16 * (au / 0.62).min(1.0).powi(2);
        let t = (v - line) / 0.24;
        if t > 0.0 && t < 1.0 && (au - 0.27).abs() < 0.055 * (1.0 - t) + 0.008 {
            out = Some((BONE[4], false));
        } else if head && (v - line).abs() < 0.032 && au < 0.66 {
            out = Some((INK, false));
        }
    } else {
        // as presas
        let t = (v - lip + 0.03) / 0.70;
        let off = au - (0.40 - 0.12 * t.clamp(0.0, 1.0).powf(1.5));
        if t > 0.0 && t < 1.0 && off.abs() < 0.085 * (1.0 - t).powf(0.8) + 0.012 {
            out = Some((tone(&BONE, 0.98 - 0.35 * t - 0.9 * (off * 4.0).clamp(-0.2, 0.35), g), false));
        }
        if head && v > lip - 0.05 {
            out = Some((INK, false));
        }
    }
    if head && oval(au, v, 0.13 + 0.10 * (v - 0.2), 0.24, 0.035, 0.085) {
        out = Some((INK, false));
    }
    if p.tongue > 0.0 {
        let t = (v - 0.46 - drop) / (0.95 * p.tongue);
        let mid = 0.06 * (t * 6.0).sin();
        let fork = t >= 0.6 && [-1.0, 1.0].iter().any(|s| (u - mid - s * (t - 0.6) * 0.6).abs() < 0.034);
        if t > 0.0 && t < 1.0 && (t < 0.62 && (u - mid).abs() < 0.042 || fork) {
            out = Some((RED[4], false));
        }
    }
    // os olhos fundos, embaixo de uma sobrancelha de osso
    if within(&[(0.14, 0.10), (0.24, -0.12), (0.80, -0.38), (0.80, -0.10), (0.62, 0.12), (0.36, 0.18)], au, v) {
        out = Some((INK, false));
    }
    if !p.blink && within(&[(0.24, 0.05), (0.33, -0.06), (0.72, -0.25), (0.70, -0.08), (0.58, 0.06), (0.38, 0.11)], au, v) {
        let e = ((au - 0.50) / 0.27).powi(2) + ((v + 0.05) / 0.20).powi(2);
        let slit = (au - 0.50 - u.signum() * p.eyes * 0.06).abs() < 0.030;
        out = Some(if slit { (INK, false) } else { (tone(&EYE, 1.0 - 0.8 * e, g), true) });
    }
    let brow = |x: f32, y: f32| within(&[(0.10, -0.02), (0.16, -0.20), (0.62, -0.46), (0.92, -0.60), (1.04, -0.72), (0.98, -0.42), (0.80, -0.31), (0.24, -0.06)], x, y);
    if brow(au, v) {
        let d = p.thin;
        let edge = v > -0.12 - 0.44 * (au - 0.2) && [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)].iter().any(|(x, y)| !brow(au + x, v + y));
        out = Some((if edge { INK } else { tone(&GREEN, 0.62 + left * 2.0 - 0.9 * (v + 0.32 + 0.35 * (au - 0.4)).clamp(-0.2, 0.3), g) }, false));
    }
    out
}

/// Uma vértebra: onde está, para onde é o chão dela, a grossura e onde fica no corpo.
struct Rib {
    x: f32,
    y: f32,
    nx: f32,
    ny: f32,
    r: f32,
    back: f32,
}

/// A que passa. Dentro da terra só se veem os olhos.
pub(super) fn crawl(c: &mut Canvas, war: &War, snake: &Shell, s: i32) {
    let land = &war.world.land;
    let t = snake.age as f32 / 1000.0;
    let gone = t * 330.0;
    let full: Vec<f32> = war.fighters.iter().filter(|f| f.swallowed()).enumerate().map(|(n, _)| war.belly(n) as f32).collect();
    let mut ribs = Vec::new();
    for back in (0..LONG).step_by(2) {
        let Some(k) = war.coil(snake, back) else { continue };
        let (side, b) = (if k.dx < 0.0 { -1.0 } else { 1.0 }, back as f32);
        let (nx, ny) = (-k.dy * side, k.dx * side);
        let sway = ((gone - b) * 0.055 + t * 3.0).sin() * 3.2 * (b / 50.0).min(1.0);
        let hump = |at: f32, wide: f32| (-((b - at) / wide).powi(2)).exp();
        let thin = ((LONG as f32 - b) / (LONG as f32 * 0.5)).clamp(0.08, 1.0).powf(0.75);
        // grossa no pescoço e onde tem alguém dentro
        let r = GIRTH * thin * (1.0 + 0.42 * hump(30.0, 17.0)) * (1.0 + 0.5 * full.iter().map(|at| hump(*at, 14.0)).sum::<f32>());
        ribs.push(Rib { x: k.x + nx * sway, y: k.y + ny * sway, nx, ny, r, back: b });
    }
    flesh(c, land, &ribs, gone, s, |color| color);
    let Some(k) = war.coil(snake, 0) else { return };
    // abre a boca para quem está na frente
    let ahead = |f: &Fighter| (f.x - k.x - k.dx * 18.0).hypot(f.y - 4.5 - k.y - k.dy * 18.0);
    let close = war.fighters.iter().filter(|f| f.alive && !f.swallowed()).map(ahead).fold(f32::MAX, f32::min);
    let open = (1.0 - (close - 20.0) / 45.0).clamp(0.12, 1.0);
    let tongue = if open < 0.2 && (t * 1.4).fract() < 0.4 { 0.9 } else { 0.0 };
    head(c, land, &Skull { x: k.x, y: k.y, dx: k.dx, dy: k.dy, size: HEAD, open, tongue, t }, s, |color| color);
}

fn put(c: &mut Canvas, x: i32, y: i32, color: u32, s: i32) {
    c.fill(x * s, y * s, (x + 1) * s, (y + 1) * s, color);
}

/// O corpo em volta das vértebras, menos dentro da terra. `tint` muda a cor no fim.
fn flesh(c: &mut Canvas, land: &Land, ribs: &[Rib], gone: f32, s: i32, tint: impl Fn(u32) -> u32) {
    if !ribs.is_empty() {
        let far = |get: fn(&Rib) -> f32| ribs.iter().map(|k| (get(k) - k.r - 1.0, get(k) + k.r + 2.0)).fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        let ((x0, x1), (y0, y1)) = (far(|k| k.x), far(|k| k.y));
        let (x0, y0, w, h) = (x0 as i32, y0 as i32, (x1 - x0) as i32 + 2, (y1 - y0) as i32 + 2);
        // para cada pixel, a vértebra mais perto
        let mut near = vec![(f32::MAX, 0usize); (w * h) as usize];
        for (i, k) in ribs.iter().enumerate() {
            let reach = k.r as i32 + 1;
            for y in (k.y as i32 - reach).max(y0)..(k.y as i32 + reach + 1).min(y0 + h) {
                for x in (k.x as i32 - reach).max(x0)..(k.x as i32 + reach + 1).min(x0 + w) {
                    let d = (x as f32 + 0.5 - k.x).hypot(y as f32 + 0.5 - k.y);
                    let at = &mut near[((y - y0) * w + x - x0) as usize];
                    if d < at.0 {
                        *at = (d, i);
                    }
                }
            }
        }
        for (i, &(d, k)) in near.iter().enumerate().filter(|(_, n)| n.0 < f32::MAX) {
            let (x, y, k) = (x0 + i as i32 % w, y0 + i as i32 / w, &ribs[k]);
            if d <= k.r && !land.at(x, y) {
                let n = ((x as f32 + 0.5 - k.x) * k.nx + (y as f32 + 0.5 - k.y) * k.ny) / k.r;
                put(c, x, y, tint(if d > k.r - 1.2 { INK } else { skin(gone - k.back, n, bayer(x, y)) }), s);
            }
        }
    }
}

/// A cabeça de lado: onde está, para onde olha, o tamanho e a boca.
struct Skull {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    size: f32,
    open: f32,
    tongue: f32,
    t: f32,
}

fn head(c: &mut Canvas, land: &Land, k: &Skull, s: i32, tint: impl Fn(u32) -> u32) {
    let side = if k.dx < 0.0 { -1.0 } else { 1.0 };
    let far = (k.size * 3.0) as i32;
    let w = 2 * far as usize;
    let (x0, y0) = (k.x as i32 - far, k.y as i32 - far);
    let (mut px, mut glow, mut neck) = (vec![0u32; w * w], vec![false; w * w], vec![false; w * w]);
    for i in 0..w * w {
        let (x, y) = (x0 + (i % w) as i32, y0 + (i / w) as i32);
        let (dx, dy) = (x as f32 + 0.5 - k.x, y as f32 + 0.5 - k.y);
        let (a, b) = ((dx * k.dx + dy * k.dy) / k.size, (dx * k.dy - dy * k.dx) * side / k.size);
        if (-1.3..2.9).contains(&a) && (-1.5..1.5).contains(&b) {
            if let Some((color, lit)) = profile(a, b, k.open, k.tongue, k.t, bayer(x, y)) {
                (px[i], glow[i], neck[i]) = (color, lit, a < -0.95);
            }
        }
    }
    outline(&mut px, w, |i, p| neck[i] || p == BONE[4] || p == RED[4]);
    for (i, p) in px.iter().enumerate().filter(|(_, p)| **p != 0) {
        let (x, y) = (x0 + (i % w) as i32, y0 + (i / w) as i32);
        if glow[i] || !land.at(x, y) {
            put(c, x, y, tint(*p), s);
        }
    }
}

/// O chefe da Selva: de pé, saindo da água (ou de onde for), com a cabeça onde ela está agora.
pub(super) fn tower(c: &mut Canvas, war: &War, b: &Boss, s: i32, tint: impl Fn(u32) -> u32 + Copy) {
    let land = &war.world.land;
    let t = war.now as f32 / 1000.0;
    let (hx, hy) = b.head();
    let low = land.h as f32;
    if hy > low + 40.0 {
        return;
    }
    let away = (hx - b.x).hypot(hy - b.y);
    // quieta, respira; esticada no bote, fica reta
    let calm = (1.0 - away / 60.0).clamp(0.0, 1.0);
    let hy = hy + (t * 2.1).sin() * 1.5 * calm;
    let striking = matches!(b.act, Some((Act::Bite, _))) && away > 14.0;
    let base = (b.x, (b.y + 112.0).min(low + 30.0).max(hy + 24.0));
    let mut spine = Vec::new();
    // da cabeça até a base, uma curva; da base para baixo, reto
    let far = ((hx - base.0).hypot(hy - base.1) / 2.0).max(8.0) as i32;
    for i in 0..=far {
        let q = i as f32 / far as f32;
        let mid = (b.x - b.dir * 14.0 * calm, if striking && away > 60.0 { hy.min(b.y) - 24.0 } else { (hy + base.1) / 2.0 });
        let (p, r) = (1.0 - q, 2.0 * q * (1.0 - q));
        let wave = (q * std::f32::consts::TAU).sin() * 6.0 * calm * -b.dir;
        spine.push((hx * p * p + mid.0 * r + base.0 * q * q + wave, hy * p * p + mid.1 * r + base.1 * q * q));
    }
    spine.extend((1..).map(|i| (base.0, base.1 + i as f32 * 2.0)).take_while(|p| p.1 < low + 20.0));
    let ribs: Vec<Rib> = spine
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let (p, n) = (spine[i.saturating_sub(2)], spine[(i + 2).min(spine.len() - 1)]);
            let long = (n.0 - p.0).hypot(n.1 - p.1).max(0.1);
            let (dx, dy) = ((n.0 - p.0) / long, (n.1 - p.1) / long);
            let back = i as f32 * 2.0;
            let swell = (-((back - 34.0) / 20.0).powi(2)).exp();
            // (a barriga virada para a frente)
            Rib { x, y, nx: dy * b.dir, ny: -dx * b.dir, r: 13.0 + 5.0 * swell, back }
        })
        .collect();
    flesh(c, land, &ribs, 0.0, s, tint);
    let spitting = matches!(b.act, Some((Act::Venom, age)) if age < b.lands(Act::Venom, b.marks.len().max(1) - 1) - 800);
    let open = if spitting { 0.75 + 0.25 * (t * 30.0).sin() } else if striking { 1.0 } else if b.gaping() { 0.62 + 0.1 * (t * 3.0).sin() } else { 0.0 };
    let tongue = if open == 0.0 && (t * 0.9).fract() < 0.3 { 0.9 } else { 0.0 };
    // no bote, a cabeça aponta para onde vai
    let (dx, dy) = if striking && away > 30.0 { ((hx - b.x) / away, (hy - b.y) / away) } else { (b.dir, 0.12) };
    let long = dx.hypot(dy);
    head(c, land, &Skull { x: hx, y: hy, dx: dx / long, dy: dy / long, size: 25.0, open, tongue, t }, s, tint);
}

/// O couro: manchas em sela com a beirada de ouro, e a barriga de placas. `n` vai de -1 (dorso) a 1.
fn skin(along: f32, n: f32, g: f32) -> u32 {
    let lit = 0.66 - 0.42 * (n + 0.30).abs().powf(1.5) + 0.20 * (scales(along / GIRTH, n, 0.42) - 0.45);
    if (n - 0.46).abs() < 0.07 {
        return GREEN[0];
    }
    if n > 0.46 {
        return tone(&BONE, 1.02 - (n - 0.46) * 1.15 - if along.rem_euclid(5.5) < 1.3 { 0.4 } else { 0.0 }, g);
    }
    let saddle = 1.02 - ((along.rem_euclid(34.0) - 17.0) / 17.0).abs() * 1.25 - (n + 0.05).clamp(0.0, 1.0) * 1.35;
    if saddle > 0.72 {
        tone(&RED, lit * 0.4, g)
    } else if saddle > 0.20 {
        tone(&RED, lit * 0.95 - 0.06, g)
    } else if saddle > 0.0 {
        tone(&GOLD, lit + 0.05, g)
    } else {
        tone(&GREEN, lit, g)
    }
}

/// A cabeça de lado, com a boca para `a` maior e o alto para `b` maior.
fn profile(a: f32, b: f32, open: f32, tongue: f32, t: f32, g: f32) -> Option<(u32, bool)> {
    const UP: [Dot; 18] = [
        (-1.25, 0.50), (-0.95, 0.66), (-0.5, 0.80), (-0.05, 0.84), (0.30, 0.80), (0.52, 0.92), (0.80, 0.78), (0.92, 0.62), (1.25, 0.52),
        (1.62, 0.40), (1.86, 0.20), (1.86, 0.02), (1.70, -0.06), (1.30, 0.0), (0.75, 0.05), (0.2, -0.06), (-0.3, -0.16), (-1.25, -0.1),
    ];
    const LOW: [Dot; 11] = [(-1.25, -0.05), (-0.3, -0.16), (0.25, -0.10), (0.8, 0.0), (1.35, -0.05), (1.66, -0.10), (1.60, -0.26), (1.1, -0.38), (0.35, -0.52), (-0.3, -0.66), (-1.25, -0.55)];
    // as duas metades abrem em volta da dobra da boca
    const HINGE: Dot = (-0.35, -0.14);
    let turn = |k: f32| {
        let (sin, cos) = k.sin_cos();
        let (x, y) = (a - HINGE.0, b - HINGE.1);
        (x * cos + y * sin + HINGE.0, y * cos - x * sin + HINGE.1)
    };
    let ((ua, ub), (la, lb)) = (turn(0.50 * open), turn(-0.62 * open));
    let (upper, lower) = (within(&UP, ua, ub), within(&LOW, la, lb));
    let gape = open > 0.08;
    let mut out = None;
    if gape {
        let (x, y) = (a - HINGE.0, b - HINGE.1);
        let (ang, d) = (y.atan2(x), x.hypot(y));
        if ang < 0.50 * open && ang > -0.62 * open && d > 0.05 && d < 1.35 {
            let lick = (y + 0.10 * open - 0.1 * (d * 3.0).sin()).abs() < 0.13 && d < 1.2;
            out = Some(tone(&RED, if lick { 0.86 - 0.3 * d } else { 0.62 - 0.42 * d }, g));
        }
    }
    if lower {
        let back = lb > -0.17 + 0.05 * la && la > -0.2;
        out = Some(if back { tone(&GREEN, 0.45 + 0.2 * la.rem_euclid(0.3), g) } else { tone(&BONE, 0.80 + 0.6 * lb - if (la * 4.5).rem_euclid(1.0) < 0.18 { 0.25 } else { 0.0 }, g) });
    }
    if upper {
        // a faixa que sai do olho e desce pelo pescoço
        let band = ub - (0.44 - 0.20 * (0.4 - ua));
        let scale = if ua < 0.75 { 0.17 * (scales(ua, ub, 0.30) - 0.45) } else { 0.0 };
        let lit = 0.44 + 0.55 * (ub / 0.85).clamp(0.0, 1.0) + scale - if ub < 0.12 { 0.16 } else { 0.0 };
        out = Some(if [0.45, 0.75, 1.05, 1.35].iter().any(|q| (ua - q).abs() < 0.022) && ub < 0.15 {
            GREEN[1]
        } else if (band - 0.15).abs() < 0.035 && ua < 0.35 {
            GOLD[3]
        } else if band.abs() < if ua < -0.6 { 0.09 } else { 0.12 } && ua < 0.30 {
            tone(&RED, 0.42 + 0.3 * ub, g)
        } else {
            tone(&GREEN, lit, g)
        });
    }
    let fang = |x: f32, y: f32, at: f32, long: f32, wide: f32, bend: f32| {
        let k = y / long;
        k > 0.0 && k < 1.0 && (x - at + bend * k.powf(1.6)).abs() < wide * (1.0 - k) + 0.02
    };
    let tooth = if gape { fang(ua, 0.02 - ub, 1.42, 0.80, 0.13, 0.28) || fang(ua, 0.02 - ub, 1.12, 0.42, 0.09, 0.28) || fang(la, lb + 0.05, 1.38, 0.34, 0.09, 0.0) } else { fang(ua, 0.02 - ub, 1.42, 0.24, 0.07, 0.0) };
    if tooth {
        out = Some(BONE[4]);
    }
    if tongue > 0.0 {
        let k = (a - 1.6) / (1.2 * tongue);
        let mid = b + 0.10 - 0.12 * (k * 5.0 + t * 14.0).sin();
        let fork = k >= 0.62 && [-1.0, 1.0].iter().any(|s| (mid - s * (k - 0.62) * 0.75).abs() < 0.05);
        if k > 0.0 && k < 1.0 && (k < 0.65 && mid.abs() < 0.05 || fork) {
            out = Some(RED[4]);
        }
    }
    if within(&[(0.31, 0.43), (0.42, 0.65), (0.84, 0.58), (0.88, 0.44), (0.62, 0.32)], ua, ub) {
        return Some(if (ua - 0.63).abs() < 0.045 { (INK, false) } else { (tone(&EYE[1..], 1.0 - 6.0 * ((ua - 0.62).powi(2) + (ub - 0.5).powi(2)), g), true) });
    }
    if within(&[(0.20, 0.40), (0.34, 0.72), (0.92, 0.64), (0.98, 0.42), (0.62, 0.24)], ua, ub) || oval(ua, ub, 1.60, 0.24, 0.09, 0.05) {
        out = Some(INK);
    }
    out.map(|c| (c, false))
}
