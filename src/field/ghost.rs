//! O susto do Parque: o trem fantasma e o palhaço que cresce no fundo contando as vezes até ele passar.
//! O palhaço é só desenho: nasce do que os dois PCs já sabem (o turno e o trem) e não passa pela rede.

use super::scene::bayer;
use super::{mix, speck, Cam};
use crate::canvas::Canvas;
use crate::war::{Phase, Shell, War};
use crate::warmap::Car;

/// Tamanho do palhaço quando faltam 1, 2, 3, 4 e 5 vezes; e rindo, com o trem passando.
const GROWS: [f32; 5] = [0.92, 0.68, 0.5, 0.35, 0.24];
const LAUGHING: f32 = 1.08;
/// Metade da altura da cara com tamanho 1, em partes da altura da janela.
const FACE: f32 = 0.285;
/// O quadro em volta da cara, em caras: esquerda, direita, cima e baixo.
const ROOM: (f32, f32, f32, f32) = (2.2, 1.5, 1.45, 2.0);
/// De quanto em quanto tempo ele se mexe (ms).
const BEAT: u64 = 90;
/// A cor do ar entre ele e a gente.
const HAZE: u32 = 0xff4a2a6e;

const NIGHT: u32 = 0xff14081a;
const BLOOD: u32 = 0xff9c1626;

/// Algarismos e letras de 5 × 7, uma linha por byte.
fn glyph(c: char) -> [u8; 7] {
    match c {
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        _ => [0; 7],
    }
}

/// Escreve com o meio em (x, y), com contorno escuro.
fn write(c: &mut Canvas, line: &str, x: i32, y: i32, px: i32, color: u32) {
    let left = x - (line.chars().count() as i32 * 6 - 1) * px / 2;
    let top = y - 7 * px / 2;
    for (grow, color) in [(1.max(px / 2), NIGHT), (0, color)] {
        for (n, ch) in line.chars().enumerate() {
            for (row, bits) in glyph(ch).into_iter().enumerate() {
                for b in (0..5).filter(|b| bits >> (4 - b) & 1 == 1) {
                    let (x0, y0) = (left + (n as i32 * 6 + b) * px, top + row as i32 * px);
                    c.fill(x0 - grow, y0 - grow, x0 + px + grow, y0 + px + grow, color);
                }
            }
        }
    }
}

/// O que muda no desenho dele de um quadro para o outro.
#[derive(Clone, Copy, PartialEq, Default)]
struct Pose {
    /// Metade da altura da cara, em pixels.
    r: i32,
    /// Quantas vezes faltam (0: o trem está passando, ou já passou).
    left: u32,
    laughing: bool,
    beat: u64,
    /// Para onde olha, de -2 a 2.
    look: i32,
    blink: bool,
}

#[derive(Default)]
pub(super) struct Clown {
    size: f32,
    /// A última vez em que o trem passou: até a próxima, ele some.
    fled: u32,
    pose: Pose,
    pic: Option<Canvas>,
    bob: f32,
}

impl Clown {
    pub fn tick(&mut self, war: &War, cam: &Cam, dt: f32) {
        let Some(left) = war.visit_in() else { return };
        let laughing = war.visitor().is_some();
        if laughing {
            self.fled = war.turn;
        }
        let gone = self.gone(war);
        let goal = if laughing {
            LAUGHING
        } else if gone {
            0.0
        } else {
            GROWS[left as usize - 1]
        };
        // da primeira vez que aparece, já está do tamanho certo
        let first = self.pic.is_none() && self.size == 0.0;
        self.size = if first { goal } else { self.size + (goal - self.size) * (dt * if gone { 3.0 } else { 2.2 }).min(1.0) };
        let t = war.now as f32 / 1000.0;
        self.bob = if laughing { (t * 21.0).sin() * 0.05 } else { (t * 1.3).sin() * 0.025 };
        let r = (self.size * FACE * cam.vh.min(420) as f32) as i32;
        if r < 6 {
            self.pic = None;
            self.size = self.size.max(0.001);
            return;
        }
        // quieto, só mexe os olhos
        let away = (war.acting().x - cam.x) / cam.vw as f32 - 0.5;
        let look = if laughing { 0 } else { (away * 5.0).round().clamp(-2.0, 2.0) as i32 };
        let blink = !laughing && war.now % 4300 < 160;
        let pose = Pose { r, left: if laughing || gone { 0 } else { left }, laughing, beat: if laughing { war.now / BEAT } else { 0 }, look, blink };
        if pose != self.pose || self.pic.is_none() {
            self.pose = pose;
            self.pic = Some(paint(&pose, self.size));
        }
    }

    /// O trem desta vez já passou?
    pub fn gone(&self, war: &War) -> bool {
        self.fled == war.turn && war.visitor().is_none()
    }

    /// O desenho e o canto dele na janela.
    pub fn shown(&self, cam: &Cam) -> Option<(&Canvas, i32, i32)> {
        let pic = self.pic.as_ref()?;
        let r = self.pose.r as f32;
        // vai um pouquinho com a câmera, que ele está longe
        let x = cam.vw as f32 * 0.5 - (cam.x + cam.vw as f32 / 2.0 - cam.land.0 as f32 / 2.0) * 0.05;
        let low = (cam.land.1 - cam.vh) as f32 - cam.y;
        // chega e vai embora por trás da cidade
        let sink = (1.0 - self.size / GROWS[4]).max(0.0);
        let y = cam.vh as f32 * (0.42 - 0.07 * self.size.min(1.0) + 0.35 * sink) + low.max(0.0) * 0.06 + self.bob * r;
        Some((pic, (x - ROOM.0 * r) as i32, (y - ROOM.2 * r) as i32))
    }
}

/// O palhaço inteiro, da cor do lugar para quem está longe até o susto de perto.
fn paint(pose: &Pose, size: f32) -> Canvas {
    let r = pose.r as f32;
    let (w, h) = (((ROOM.0 + ROOM.1) * r) as i32, ((ROOM.2 + ROOM.3) * r) as i32);
    let mut c = Canvas::new(w as usize, h as usize);
    let haze = (0.62 * (1.0 - size)).clamp(0.0, 0.5);
    let beat = pose.beat as i32;
    // a boca abre e fecha, e a cabeça balança de um lado para o outro
    let open = if pose.laughing { [0.55, 1.0, 0.8, 0.35][beat as usize % 4] } else { 0.1 * size };
    let tilt = if pose.laughing { [-0.09, -0.03, 0.05, 0.1, 0.04, -0.04][beat as usize % 6] } else { 0.0 };
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / r - ROOM.0, (y as f32 + 0.5) / r - ROOM.2);
            // só a cabeça balança
            let head = (u + tilt * (v - 1.0), v + tilt * u * 0.6);
            let grain = bayer(x, y);
            let (color, glow) = match face(head.0, head.1, open, pose, grain).or_else(|| body(u, v, grain)) {
                Some(k) => k,
                None => continue,
            };
            c.px[(y * w + x) as usize] = if glow { color } else { mix(color, HAZE, haze) };
        }
    }
    let at = |u: f32, v: f32| (((u + ROOM.0) * r) as i32, ((v + ROOM.2) * r) as i32);
    if pose.left > 0 {
        balloon(&mut c, at(-1.42, -0.55), at(-1.2, 0.98), r, haze, pose.left);
    }
    if pose.laughing {
        // HA HA HA em volta dele
        for (i, (u, v)) in [(1.12, -0.95), (-1.45, -1.0), (-1.72, -0.1), (1.12, 0.3)].into_iter().enumerate() {
            let step = (beat + i as i32 * 3) % 12;
            if step < 8 {
                let (x, y) = at(u, v - step as f32 * 0.02);
                write(&mut c, "HA", x, y, ((r * 0.035) as i32 + step / 4).max(2), if i % 2 == 0 { 0xffffe27a } else { 0xffff6a5a });
            }
        }
    }
    c
}

/// Dentro da elipse com o meio em (x, y)?
fn oval(u: f32, v: f32, x: f32, y: f32, rx: f32, ry: f32) -> bool {
    let (a, b) = ((u - x) / rx, (v - y) / ry);
    a * a + b * b <= 1.0
}

/// A cabeça no ponto (u, v), com a cara de -1 a 1. A cor e se ela brilha no escuro.
fn face(u: f32, v: f32, open: f32, pose: &Pose, grain: f32) -> Option<(u32, bool)> {
    let side = u.abs();
    // chapeuzinho torto
    let (hu, hv) = (u - 0.2 + (v + 1.1) * 0.25, v + u * 0.18);
    if hu.abs() < 0.2 && (-1.36..-0.98).contains(&hv) || hu.abs() < 0.32 && (-1.0..-0.93).contains(&hv) {
        return Some((if (-1.1..-1.0).contains(&hv) { BLOOD } else if hu < -0.1 { 0xff40304e } else { 0xff241a2e }, false));
    }
    if !oval(u, v, 0.0, 0.0, 0.8, 1.0) {
        // três tufos de cada lado
        let tuft = [(0.86, -0.42, 0.34), (1.04, -0.08, 0.32), (0.88, 0.24, 0.26)].into_iter().find(|t| oval(side, v, t.0, t.1, t.2, t.2 * 1.05));
        let (x, y, r) = tuft?;
        let curl = ((side - x) * 14.0 / r.max(0.1)).sin() * ((v - y) * 11.0 / r.max(0.1)).cos();
        let low = (v - y) / r + curl * 0.35;
        return Some((if low + grain * 0.5 > 0.55 { 0xff7a1c1a } else if low < -0.45 { 0xffe8652c } else { 0xffc03a20 }, false));
    }
    let eye = |ex: f32| (u - ex * 0.33, v + 0.2);
    for ex in [-1.0f32, 1.0] {
        let (a, b) = eye(ex);
        if oval(a, b, 0.0, 0.0, 0.2, 0.23) {
            let (px, py) = (pose.look as f32 * 0.035, if pose.laughing { -0.03 } else { 0.03 });
            let lid = if pose.blink { 1.0 } else if pose.laughing { -0.12 } else { -0.1 - 0.12 * a * ex };
            // a pálpebra pesada, e lá no fundo uma brasa
            return Some(if b < lid {
                (if b > lid - 0.03 { NIGHT } else { 0xff5a4668 }, false)
            } else if oval(a, b, px, py, 0.035, 0.035) {
                (0xfffff3b0, true)
            } else if oval(a, b, px, py, 0.085, 0.085) {
                (0xffff4a2a, true)
            } else if oval(a, b, px, py, 0.12, 0.12) && grain > 0.5 {
                (0xffa01c1c, true)
            } else {
                (NIGHT, false)
            });
        }
        // o losango que atravessa o olho, escorrido
        let long = if b < 0.0 { 0.42 } else { 0.56 };
        if a.abs() < 0.085 * (1.0 - b.abs() / long) {
            return Some((BLOOD, false));
        }
        // sobrancelha brava
        let brow = b + 0.32 + a * ex * 0.55;
        if a.abs() < 0.24 && (0.0..0.07).contains(&(brow + 0.1)) {
            return Some((NIGHT, false));
        }
    }
    if oval(u, v, 0.0, 0.12, 0.16, 0.155) {
        return Some((if oval(u, v, -0.055, 0.06, 0.05, 0.045) { 0xffffb0a0 } else if v + grain * 0.08 > 0.21 { 0xff971a24 } else { 0xffd8323a }, false));
    }
    // o sorriso, de orelha a orelha
    let wide = 0.66;
    if side < wide {
        let k = 1.0 - (side / wide) * (side / wide);
        let (top, low) = (0.2 + 0.2 * k, 0.24 + (0.3 + 0.36 * open) * k);
        if (top..low).contains(&v) {
            // dentes pontudos em cima e embaixo
            let saw = |shift: f32| ((u + shift) / 0.12).rem_euclid(1.0);
            let point = |t: f32| 1.0 - (2.0 * t - 1.0).abs();
            let (up, down) = ((v - top) / (0.07 + 0.1 * k), (low - v) / (0.06 + 0.08 * k));
            let tooth = up < 0.25 + 0.75 * point(saw(0.0)) || down < 0.2 + 0.8 * point(saw(0.06));
            let tongue = pose.laughing && oval(u, v, 0.0, low, 0.3 * k, 0.16 * open);
            return Some((if tooth { if grain > 0.75 { 0xffc9b77c } else { 0xffeadfa8 } } else if tongue { 0xff8c2236 } else { 0xff1c040a }, false));
        }
        if (top - 0.065..low + 0.075).contains(&v) {
            return Some((if v > low { 0xff7c1220 } else { BLOOD }, false));
        }
    }
    // as covinhas nas pontas da boca
    if oval(side, v, 0.67, 0.2, 0.06, 0.07) {
        return Some((BLOOD, false));
    }
    // maquiagem velha: clara no meio, suja na beirada, com rachaduras
    let edge = (u / 0.8) * (u / 0.8) + v * v + (u + v) * 0.12;
    let crack = speck((u * 9.0 + (v * 6.0).sin() * 1.4) as i32, 71) % 5 == 0 && ((u * 9.0 + (v * 6.0).sin() * 1.4).fract().abs() < 0.09) && v < -0.35;
    Some((if crack || edge + grain * 0.3 > 1.08 { 0xff8f86a4 } else if edge + grain * 0.3 > 0.78 { 0xffc4bccb } else { 0xffefe9dc }, false))
}

/// Do pescoço para baixo: a gola, os ombros e a luva que acena.
fn body(u: f32, v: f32, grain: f32) -> Option<(u32, bool)> {
    let side = u.abs();
    // as luvas
    for (x, y) in [(-1.2, 1.04), (1.18, 1.1)] {
        let finger = (0..4).any(|i| oval(u, v, x - 0.18 + i as f32 * 0.12, y - 0.17 + 0.03 * ((i - 1) * (i - 2)) as f32, 0.065, 0.13));
        if finger || oval(u, v, x, y, 0.23, 0.17) {
            let line = ((u - x + 0.12) / 0.12).rem_euclid(1.0) < 0.16 && v < y - 0.02;
            return Some((if line { 0xff8f86a4 } else if v + grain * 0.1 > y + 0.1 { 0xffb9b0c4 } else { 0xfff1ecf2 }, false));
        }
    }
    let folds = ((u * 5.0).rem_euclid(1.0) - 0.5).abs();
    if v > 0.7 && oval(u, v, 0.0, 1.02 + folds * 0.1, 0.92, 0.24) {
        return Some((if folds < 0.12 { 0xff6b2030 } else if (u * 5.0).floor() as i32 % 2 == 0 { 0xffe9e2d0 } else { 0xffc23a34 }, false));
    }
    if v < 1.0 {
        return None;
    }
    let half = 0.55 + ((v - 1.0) * 1.6).min(0.62) + (v - 1.0) * 0.1;
    let button = [1.42, 1.78].iter().any(|y| oval(u, v, 0.0, *y, 0.1, 0.1));
    (side < half).then(|| (if button { 0xfff0a53a } else if (u * 3.0).floor() as i32 % 2 == 0 { 0xff4a2470 } else { 0xff331552 }, false))
}

/// O balão com o número, preso na luva.
fn balloon(c: &mut Canvas, (x, y): (i32, i32), hand: (i32, i32), r: f32, haze: f32, left: u32) {
    // por menor que ele esteja, o número dá para ler
    let (rx, ry) = ((r * 0.4).max(11.0), (r * 0.47).max(13.0));
    let y = y - (ry - r * 0.47) as i32;
    let foot = y + ry as i32;
    let n = (hand.1 - foot).max(1);
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let sway = (t * 6.0).sin() * r * 0.04;
        let sx = (x as f32 + (hand.0 - x) as f32 * t + sway) as i32;
        c.fill(sx, foot + k, sx + 1.max((r / 60.0) as i32), foot + k + 1, mix(0xffd9d2e6, HAZE, haze));
    }
    for dy in -(ry as i32)..=ry as i32 + 2 {
        let k = dy as f32 / ry;
        // redondo em cima, mais fino embaixo, e o nó
        let half = if dy > ry as i32 { (dy - ry as i32 + 1) as f32 } else { (1.0 - k * k).max(0.0).sqrt() * rx * if k > 0.0 { 1.0 - 0.14 * k } else { 1.0 } };
        for dx in -(half as i32)..=half as i32 {
            let (a, grain) = (dx as f32 / rx, bayer(x + dx + 64, y + dy + 64));
            let shine = oval(a, k, -0.45, -0.5, 0.16, 0.2);
            let dark = a + k + grain * 0.4 > 0.95;
            let color = if shine { 0xffffa79a } else if dark { 0xff8e1420 } else { 0xffd3242f };
            c.fill(x + dx, y + dy, x + dx + 1, y + dy + 1, mix(color, HAZE, haze * 0.5));
        }
    }
    write(c, &left.to_string(), x, y, ((r * 0.085) as i32).max(2), 0xffffffff);
}

/// Um trem inteiro, do último vagão até a locomotiva, meio transparente nas pontas do trilho.
pub(super) fn train(c: &mut Canvas, war: &War, train: &Shell, s: i32) {
    let rail = &war.world.land.rail;
    let last = rail.ms.last().copied().unwrap_or(0) as f32;
    // aparece saindo do túnel e some entrando nele
    let fade = (train.age as f32 / 260.0).min((last + 350.0 - train.age as f32) / 300.0).clamp(0.0, 1.0);
    for car in war.cars(train).iter().rev() {
        let (x, y) = (car.x as i32, car.y as i32);
        for dy in -28..=28 {
            for dx in -28..=28 {
                let (fx, fy) = ((x + dx) as f32 + 0.5 - car.x, (y + dy) as f32 + 0.5 - car.y);
                let (a, b) = (fx * car.dx + fy * car.dy, fx * car.ux + fy * car.uy);
                let color = if car.n == 0 { engine(a, b, train.age) } else { wagon(a, b, car.n, train.age) };
                let glow = color == 0 && (engine_edge(a, b, car) && (x + dx + y + dy) & 1 == 0);
                let color = if glow { 0x707dffb0 } else { color };
                if color != 0 {
                    let color = ((color >> 24) as f32 * fade) as u32 * 0x0100_0000 | color & 0xffffff;
                    c.fill((x + dx) * s, (y + dy) * s, (x + dx + 1) * s, (y + dy + 1) * s, color);
                }
            }
        }
    }
}

/// Na vez do trem, luzinhas correm pelo trilho, no sentido em que ele vem.
pub(super) fn alarm(c: &mut Canvas, war: &War, s: i32) {
    if war.visit_in() != Some(1) || !matches!(war.phase, Phase::Turn { .. }) {
        return;
    }
    let step = (war.now / 90) as usize;
    for (i, (x, y)) in war.world.land.rail.dots.iter().enumerate().step_by(8) {
        let on = (i / 8 + 1_000_000 - step % 1_000_000) % 6;
        if on < 2 {
            let color = if on == 0 { 0xfffff0a0 } else { 0xffff5040 };
            c.fill((x - 1) * s, (y + 1) * s, (x + 1) * s, (y + 3) * s, color);
        }
    }
}

/// A aura verde, em volta de cada vagão.
fn engine_edge(a: f32, b: f32, car: &Car) -> bool {
    let (long, high) = if car.n == 0 { (17.0, 23.0) } else { (12.0, 20.0) };
    oval(a, b, 0.0, high * 0.45, long, high * 0.66)
}

/// A roda no ponto (a, b), girando.
fn wheel(a: f32, b: f32, x: f32, r: f32, age: u64) -> u32 {
    let (dx, dy) = (a - x, b - r);
    let d = dx.hypot(dy);
    if d > r {
        return 0;
    }
    let turn = age as f32 / 60.0;
    let spoke = (dx * turn.cos() - dy * turn.sin()).abs() < 0.6;
    if d > r - 1.0 { 0xff9a92c4 } else if spoke { 0xff6d6594 } else { 0xff1b1528 }
}

/// A locomotiva, com a frente para `a` maior e o trilho em `b` = 0.
fn engine(a: f32, b: f32, age: u64) -> u32 {
    let inside = |a0: f32, a1: f32, b0: f32, b1: f32| (a0..a1).contains(&a) && (b0..b1).contains(&b);
    // a caveira da frente
    if oval(a, b, 11.0, 10.5, 5.0, 5.6) || inside(8.5, 14.5, 3.0, 7.0) {
        let eye = [9.4, 13.4].iter().any(|x| oval(a, b, *x, 11.0, 1.5, 1.7));
        if eye {
            return if (age / 110).is_multiple_of(5) { 0xffffc04a } else { 0xffff3b30 };
        }
        let teeth = b < 6.0 && (a as i32).rem_euclid(2) == 0;
        return if teeth || oval(a, b, 11.5, 7.8, 0.9, 0.9) { 0xff2a1f38 } else if a < 8.0 { 0xffb9c7b4 } else { 0xffeef5e6 };
    }
    if let Some(k) = [(-9.0, 3.6), (0.5, 2.8), (6.5, 2.8)].iter().map(|k| wheel(a, b, k.0, k.1, age)).find(|k| *k != 0) {
        return k;
    }
    // o limpa-trilhos
    if inside(10.0, 17.0, 0.0, 4.0) && a < 17.0 - b * 1.6 {
        return if (a as i32).rem_euclid(2) == 0 { 0xffd8c07a } else { 0xff7a6440 };
    }
    if inside(2.0, 7.0, 17.0, 20.0) || inside(3.0, 6.0, 13.0, 18.0) {
        return if b > 19.0 { 0xffb02f3c } else { 0xff2a2142 };
    }
    if inside(-15.0, -3.0, 18.5, 21.0) {
        return 0xffb02f3c;
    }
    if inside(-13.0, -4.0, 4.0, 19.0) {
        // o maquinista, no brilho da fornalha
        let glass = inside(-11.5, -5.5, 11.0, 17.0);
        return if glass && oval(a, b, -8.0, 12.5, 1.9, 2.4) { 0xff10231c } else if glass { 0xff8dffb8 } else if b < 6.0 { 0xffc9a13b } else { 0xff3c3064 };
    }
    if inside(-4.0, 9.0, 4.0, 13.0) {
        return if (5.0..6.0).contains(&b) { 0xffc9a13b } else if b > 11.0 { 0xff5a4a92 } else if (a as i32).rem_euclid(5) == 0 { 0xff211936 } else { 0xff352a5a };
    }
    0
}

/// Um vagão aberto, com um passageiro que não paga passagem.
fn wagon(a: f32, b: f32, n: i32, age: u64) -> u32 {
    let inside = |a0: f32, a1: f32, b0: f32, b1: f32| (a0..a1).contains(&a) && (b0..b1).contains(&b);
    if let Some(k) = [-6.0, 6.0].iter().map(|x| wheel(a, b, *x, 2.4, age)).find(|k| *k != 0) {
        return k;
    }
    if inside(9.0, 13.5, 3.0, 4.5) {
        return 0xff6d6594;
    }
    let lip = 9.5 + a.abs() * 0.12;
    if a.abs() < 10.0 && (2.5..lip).contains(&b) {
        let paint = [0xff7a2f9a, 0xffa82a3c, 0xff20786c, 0xffb0641e][n as usize % 4];
        return if b > lip - 1.5 { 0xffd8b04a } else if oval(a, b, 0.0, 6.0, 2.0, 2.0) { 0xfff0d68a } else if b < 4.0 { 0xff2a2142 } else { paint };
    }
    // o fantasma balança os braços
    let sway = (age as f32 / 130.0 + n as f32 * 1.7).sin();
    let (a, b) = (a - sway * 0.8, b - sway.abs());
    let arm = [-1.0f32, 1.0].iter().any(|d| (4.0..8.5).contains(&(a * d)) && (b - 13.0 - (a * d - 4.0) * 0.9).abs() < 1.1);
    if arm || oval(a, b, 0.0, 15.0, 4.6, 5.0) || a.abs() < 4.6 && (9.0..15.0).contains(&b) {
        let bones = n % 2 == 0;
        let hole = [1.0, 3.4].iter().any(|x| oval(a, b, *x - 1.0, 16.0, 1.0, 1.4)) || oval(a, b, 1.2, 12.6, 1.2, 1.0);
        return if hole { 0xff1a1030 } else if bones { 0xe8f2ead0 } else { 0xd8d4fbe8 };
    }
    0
}
