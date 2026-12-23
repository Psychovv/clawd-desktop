//! A cobra gigante da Selva: corre pelas grutas, de ilha em ilha.

use super::ghost::oval;
use super::scene::bayer;
use crate::canvas::Canvas;
use crate::war::{Fighter, Shell, War, LONG};

const GREEN: [u32; 6] = [0xff071f22, 0xff0d3b36, 0xff17604a, 0xff2f8f4e, 0xff74c653, 0xffd2f58a];
const RED: [u32; 6] = [0xff16060f, 0xff380c1c, 0xff6b1526, 0xffa8262c, 0xffdf5230, 0xffffa14a];
const BONE: [u32; 5] = [0xff4a2f22, 0xff7d5836, 0xffb68a50, 0xffe2c07c, 0xfffff0c0];
const GOLD: [u32; 5] = [0xff5a3208, 0xffa8640e, 0xffe8a020, 0xffffd34d, 0xfffff3b0];
const EYE: [u32; 4] = [0xffc22a14, 0xffff6a1a, 0xffffb92e, 0xfffff08a];
const INK: u32 = 0xff050d12;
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
    let put = |c: &mut Canvas, x: i32, y: i32, color: u32| c.fill(x * s, y * s, (x + 1) * s, (y + 1) * s, color);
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
                put(c, x, y, if d > k.r - 1.2 { INK } else { skin(gone - k.back, n, bayer(x, y)) });
            }
        }
    }
    let Some(k) = war.coil(snake, 0) else { return };
    // abre a boca para quem está na frente
    let ahead = |f: &Fighter| (f.x - k.x - k.dx * 18.0).hypot(f.y - 4.5 - k.y - k.dy * 18.0);
    let close = war.fighters.iter().filter(|f| f.alive && !f.swallowed()).map(ahead).fold(f32::MAX, f32::min);
    let open = (1.0 - (close - 20.0) / 45.0).clamp(0.12, 1.0);
    let tongue = if open < 0.2 && (t * 1.4).fract() < 0.4 { 0.9 } else { 0.0 };
    let side = if k.dx < 0.0 { -1.0 } else { 1.0 };
    let far = 60;
    let w = 2 * far as usize;
    let (x0, y0) = (k.x as i32 - far, k.y as i32 - far);
    let (mut px, mut glow, mut neck) = (vec![0u32; w * w], vec![false; w * w], vec![false; w * w]);
    for i in 0..w * w {
        let (x, y) = (x0 + (i % w) as i32, y0 + (i / w) as i32);
        let (dx, dy) = (x as f32 + 0.5 - k.x, y as f32 + 0.5 - k.y);
        let (a, b) = ((dx * k.dx + dy * k.dy) / HEAD, (dx * k.dy - dy * k.dx) * side / HEAD);
        if (-1.3..2.9).contains(&a) && (-1.5..1.5).contains(&b) {
            if let Some((color, lit)) = profile(a, b, open, tongue, t, bayer(x, y)) {
                (px[i], glow[i], neck[i]) = (color, lit, a < -0.95);
            }
        }
    }
    outline(&mut px, w, |i, p| neck[i] || p == BONE[4] || p == RED[4]);
    for (i, p) in px.iter().enumerate().filter(|(_, p)| **p != 0) {
        let (x, y) = (x0 + (i % w) as i32, y0 + (i / w) as i32);
        if glow[i] || !land.at(x, y) {
            put(c, x, y, *p);
        }
    }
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
