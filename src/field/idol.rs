//! O ídolo de ouro no altar, a pedra com cara de poucos amigos e o templo que acorda.

use super::ghost::oval;
use super::scene::{bayer, Light};
use super::{dot, px};
use crate::canvas::Canvas;
use crate::war::{Shell, War, ROUND, TREMBLE};
use crate::warmap::{faces, torches, Spot};

const ART: [&str; 22] = [
    "......R...Y...R......",
    ".....GRG.YRY.GRG.....",
    "..B..GRG.YRY.GRG..B..",
    ".BTB.GGG.YYY.GGG.BTB.",
    ".BTB..GYYYYYYYG..BTB.",
    "..BB.yYYYYYYYYYo.BB..",
    "...yyYYYYYYYYYYYoo...",
    "...yhhhhhhhhhhhhho...",
    "...oDTDRDTDRDTDRDo...",
    "...YYYYYYYYYYYYYYo...",
    ".O.YYkkYYYYYYYkkYo.O.",
    "OYoYkrrkYYYYYkrrkooYO",
    "OYoYkrrkYYoYYkrrkooYO",
    ".O.YYkkYYoooYYkkYo.O.",
    "...YYYYYYYYYYYYYoo...",
    "...YyDkDkDkDkDkDoo...",
    "...YYDkDkDkDkDkDoo...",
    "...oYYYYYYYYYYYooo...",
    "...oooooooooooooDD...",
    "...Yo.Yo.....Yo.oD...",
    "...Yo.Yo.....Yo.oD...",
    "..DDDDDDDDDDDDDDDDD..",
];

fn paint(ch: u8) -> u32 {
    match ch {
        b'Y' => 0xffffd34d,
        b'y' | b'h' => 0xfffff3b0,
        b'o' => 0xffe8a020,
        b'O' => 0xffa8640e,
        b'D' => 0xff7a4a0c,
        b'k' => 0xff3a1c06,
        b'r' => 0xffff3b30,
        b'R' => 0xffe0483e,
        b'G' => 0xff35ab9c,
        b'B' => 0xff2c6fa8,
        b'T' => 0xff4ad0c0,
        _ => 0,
    }
}

/// O ídolo com o pé em (x, y), brilhando para chamar quem passa.
pub(super) fn idol(c: &mut Canvas, (x, y): (f32, f32), now: u64, s: i32) {
    let t = now as f32 / 1000.0;
    // raios girando atrás, só para cima do altar
    for i in 0..10 {
        let a = i as f32 * std::f32::consts::TAU / 10.0 + t * 0.7;
        for k in 0..5 {
            let far = 14.0 + k as f32 * 2.4 + (t * 3.0 + i as f32).sin() * 1.5;
            let (dx, dy) = (a.cos() * far, a.sin() * far * 0.9);
            if dy < 9.0 {
                dot(c, x + dx, y - 11.0 + dy, 1.2, ((150 - k * 26) as u32) << 24 | 0xffe9a0, s);
            }
        }
    }
    let (x0, y0) = (x.round() as i32 - 10, y.round() as i32 - ART.len() as i32);
    // o brilho que passa de lado a lado
    let shine = (t * 26.0) as i32 % 70;
    for (j, row) in ART.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate().filter(|(_, ch)| *ch != b'.') {
            let (i, j) = (i as i32, j as i32);
            let color = if (i + j - shine).abs() < 2 && matches!(ch, b'Y' | b'o') { 0xfffffbe0 } else { paint(ch) };
            c.fill((x0 + i) * s, (y0 + j) * s, (x0 + i + 1) * s, (y0 + j + 1) * s, color);
        }
    }
}

/// A pedra, com o meio em (x, y) e girada em `turn`.
fn stone(c: &mut Canvas, (x, y): (f32, f32), turn: f32, s: i32) {
    const GRAY: [u32; 5] = [0xffe0e3ea, 0xffb4b9c8, 0xff868ba0, 0xff5c6178, 0xff3a3d50];
    const DARK: u32 = 0xff1d1f2b;
    let (cos, sin) = (turn.cos(), turn.sin());
    let (cx, cy) = (x.round() as i32, y.round() as i32);
    let r = ROUND + 0.6;
    for j in -13..=13i32 {
        for i in -13..=13i32 {
            let (dx, dy) = (i as f32 / r, j as f32 / r);
            let d = dx.hypot(dy);
            if d > 1.0 {
                continue;
            }
            let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
            let side = u.abs();
            // (a luz fica parada; a cara gira)
            let chip = super::speck((u * 6.0).floor() as i32 + 50, (v * 6.0).floor() as i32 + 50) % 7 == 0;
            let k = 1.7 + (dx + dy) * 1.3 + d * d * d * 0.9 + if chip { 0.8 } else { 0.0 } + bayer(cx + i, cy + j) - 0.5;
            let mut color = GRAY[(k.max(0.0) as usize).min(4)];
            if (0.76..0.86).contains(&d) {
                color = GRAY[3];
            }
            if oval(side, v, 0.38, -0.16, 0.25, 0.2) {
                color = if oval(side, v, 0.36, -0.1, 0.14, 0.12) { 0xffff5a30 } else { DARK };
            }
            // sobrancelha brava, nariz e dentes
            if (v + 0.46 - 0.4 * (0.62 - side)).abs() < 0.075 && (0.08..0.7).contains(&side) {
                color = DARK;
            }
            if side < 0.08 && (-0.08..0.14).contains(&v) {
                color = GRAY[3];
            }
            if side < 0.52 && (0.26..0.62).contains(&v) {
                let tooth = ((u * 5.5 + 10.0).fract() < 0.6) && !(0.4..0.48).contains(&v);
                color = if tooth { GRAY[0] } else { DARK };
            }
            if d > 0.92 {
                color = DARK;
            }
            c.fill((cx + i) * s, (cy + j) * s, (cx + i + 1) * s, (cy + j + 1) * s, color);
        }
    }
}

/// A pedra que rola (ou treme no teto, prestes a cair).
pub(super) fn boulder(c: &mut Canvas, war: &War, b: &Shell, s: i32) {
    let from = war.loft().map_or(b.x, |l| l.0);
    let shy = if b.age < TREMBLE { ((b.age as f32 / 24.0).sin() * 1.2, 0.0) } else { (0.0, 0.0) };
    stone(c, (b.x + shy.0, b.y - ROUND), (b.x - from) / ROUND, s);
}

/// O que o templo mostra: a pedra esperando no teto; depois do ídolo, os olhos das paredes.
pub(super) fn temple(c: &mut Canvas, war: &War, s: i32) {
    let Some((x, y)) = war.world.land.spot(Spot::Idol) else { return };
    if !war.awake() {
        if let Some((x, y)) = war.loft().filter(|l| war.world.land.at(l.0 as i32, l.1 as i32 - 27)) {
            stone(c, (x, y - ROUND), 0.0, s);
        }
        return;
    }
    let side = war.slope();
    let blink = (war.now / 160) % 19 == 0;
    for (dx, dy) in faces() {
        let (x, y) = (x as f32 + side * dx as f32, (y + dy) as f32);
        // (a cara pode ter ido embora numa explosão)
        if blink || !war.world.land.at(x as i32, y as i32 + 5) && war.world.land.mat(x as i32, y as i32 + 5) == 0 {
            continue;
        }
        for d in [-3.5, 3.5] {
            dot(c, x + d, y, 4.2, 0x90ff2a18, s);
            dot(c, x + d, y, 2.4, 0xffff5a30, s);
            c.fill(px(x + d - 0.5, s), px(y - 0.5, s), px(x + d + 0.5, s), px(y + 0.5, s), 0xffffe0b0);
        }
    }
}

/// O brilho do ídolo; e as tochas, vermelhas depois que ele se foi.
pub(super) fn glow(war: &War) -> Vec<Light> {
    let Some((x, y)) = war.world.land.spot(Spot::Idol) else { return Vec::new() };
    if !war.awake() {
        return vec![Light { x: x as f32, y: y as f32 - 11.0, r: 34.0, power: 0.4 + 0.08 * (war.now as f32 / 300.0).sin(), color: 0xffffd34d }];
    }
    let side = war.slope();
    let flame = |i: usize| 0.42 + 0.1 * (war.now as f32 / 90.0 + i as f32 * 2.1).sin();
    torches().iter().enumerate().map(|(i, (dx, dy))| Light { x: x as f32 + side * *dx as f32, y: (y + dy) as f32, r: 26.0, power: flame(i), color: 0xffff4a20 }).collect()
}
