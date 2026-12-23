//! O susto do Parque: o trem fantasma e o palhaço que cresce no fundo contando as vezes até ele passar.
//! O palhaço é só desenho: nasce do que os dois PCs já sabem (o turno e o trem) e não passa pela rede.

use crate::canvas::Canvas;
use crate::war::{Phase, Shell, War};
use crate::warmap::Car;



/// Dentro da elipse com o meio em (x, y)?
fn oval(u: f32, v: f32, x: f32, y: f32, rx: f32, ry: f32) -> bool {
    let (a, b) = ((u - x) / rx, (v - y) / ry);
    a * a + b * b <= 1.0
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
    if war.train_in() != Some(1) || !matches!(war.phase, Phase::Turn { .. }) {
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
