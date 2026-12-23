//! O Vulcão, o maior mapa: um cone (ou uma caldeira) no meio, com magma por dentro e túneis que saem em
//! alturas diferentes; de cada lado, do outro lado da lava, um lugar esquecido.

use super::mass::{rough, Brush};
use super::{Dice, Land, Spot, BACK, DARK, GROUND, MAGMA, METAL, PAPER, RED, SAIL, STONE, WOOD};

/// Metade da base do cone.
const WIDE: i32 = 350;

pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let mid = land.w / 2 + d.int(-40, 40);
    // (cada lado desenhado como se fosse o esquerdo)
    let sides = [(b, mid - WIDE), (b.other(), land.w - 1 - mid - WIDE)];
    [cone, caldera][d.int(0, 1) as usize](land, d, b, mid);
    let wings: [fn(&mut Land, &mut Dice, Brush, i32) -> (i32, i32); 3] = [temple, hook, bones];
    let (l, r) = (d.int(0, 2), d.int(1, 2));
    for ((b, foot), kind) in sides.into_iter().zip([l, (l + r) % 3]) {
        let end = foot - d.int(34, 46);
        let from = wings[kind as usize](land, d, b, end);
        // a ponte por cima da lava, do alto da ala até o ombro do cone
        let to = foot + if from.1 < land.h - 200 { 168 } else { 70 };
        if let Some(y) = b.floor(land, b.x(to), 100) {
            b.beam(land, from, (to, y), true);
        }
    }
}

/// O vulcão: a cratera, a câmara de magma e os túneis.
fn cone(land: &mut Land, d: &mut Dice, b: Brush, c: i32) {
    let h = land.h;
    let tall = d.int(396, 416);
    let j = d.int(-12, 12);
    // de um lado, um ombro largo; do outro, a encosta desce comprida
    b.skyline(
        land,
        &[
            (c - WIDE, 58),
            (c - 296, 116),
            (c - 236, 196 + j),
            (c - 168, 204 + j),
            (c - 104, 320),
            (c - 46, tall),
            (c + 46, tall),
            (c + 100, 322),
            (c + 176, 262 - j),
            (c + 226, 172),
            (c + 290, 126),
            (c + WIDE, 58),
        ],
        true,
        d,
    );
    let top = h - tall;
    b.open(land, &[(c - 20, top - 4, 30), (c, top + 12, 34), (c + 20, top - 4, 30)]);
    // a câmara, com a lava lá no fundo e uma ponte de pedra
    b.burrow(land, &[(c - 104, 384, 28), (c - 36, 344, 50), (c + 44, 346, 48), (c + 110, 380, 26)]);
    b.burrow(land, &[(c - 4, 400, 34), (c, h, 42)]);
    // os túneis: um sai no pé, um no ombro, e do outro lado um no meio da encosta e outro embaixo
    b.burrow(land, &[(c - 104, 392, 16), (c - 190, 410, 14), (c - 262, 412, 14), (c - 330, 402, 15)]);
    b.burrow(land, &[(c - 60, 330, 14), (c - 118, 296, 13), (c - 190, 296, 15), (c - 250, 300, 16)]);
    b.burrow(land, &[(c + 104, 376, 16), (c + 160, 336, 14), (c + 200, 312, 14), (c + 262, 304, 18)]);
    b.burrow(land, &[(c + 120, 392, 15), (c + 200, 424, 14), (c + 280, 420, 14), (c + 330, 402, 14)]);
    for x in -62..=58i32 {
        let y = 402 + x * x / 420;
        let x = b.x(c + x);
        land.rect(x, y, 1, 7, STONE);
    }
    // o magma subindo pelo meio da pedra
    b.sweep(&[(c - 6, top + 58, 6), (c + 8, top + 100, 9), (c - 8, top + 150, 10), (c + 4, 300, 13)], 3.0, |x, y| {
        if land.mat(x, y) == GROUND {
            land.set(x, y, MAGMA);
        }
    });
    let x = b.x(c);
    let y = b.floor(land, x, top).unwrap_or(top + 40);
    land.spots.push((Spot::Vent, x, y - 2));
    land.spots.push((Spot::Spring, x, y));
    for x in [c - 268, c + 252] {
        spring(land, b, x, 260);
    }
}

/// O vulcão que já desabou: uma caldeira larga, com um cone novo crescendo no meio dela.
fn caldera(land: &mut Land, d: &mut Dice, b: Brush, c: i32) {
    let h = land.h;
    let (l, r) = (d.int(318, 344), d.int(270, 300));
    b.skyline(
        land,
        &[
            (c - WIDE, 58),
            (c - 290, 130),
            (c - 236, 206),
            (c - 176, l - 16),
            (c - 140, l),
            (c - 104, 246),
            (c - 62, 216),
            (c - 30, 262),
            (c - 14, 296),
            (c + 14, 296),
            (c + 30, 262),
            (c + 62, 214),
            (c + 112, 226),
            (c + 156, r),
            (c + 200, r - 10),
            (c + 262, 170),
            (c + WIDE, 58),
        ],
        true,
        d,
    );
    b.open(land, &[(c, h - 300, 17), (c, h - 284, 15)]);
    // embaixo, um rio de lava de ponta a ponta, com duas saídas para a caldeira
    b.burrow(land, &[(c - 330, 396, 15), (c - 250, 398, 16), (c - 150, 388, 26), (c - 40, 380, 32), (c + 60, 384, 32), (c + 160, 392, 24), (c + 260, 402, 16), (c + 330, 398, 15)]);
    b.burrow(land, &[(c - 90, 366, 14), (c - 118, 320, 13), (c - 84, 280, 14)]);
    b.burrow(land, &[(c + 100, 372, 14), (c + 134, 336, 13), (c + 98, 288, 14)]);
    b.burrow(land, &[(c - 118, 318, 13), (c - 190, 306, 14), (c - 256, 316, 16)]);
    b.burrow(land, &[(c + 134, 336, 13), (c + 206, 310, 14), (c + 262, 318, 16)]);
    for (x, half) in [(c - 20, 24), (c + 72, 20)] {
        b.burrow(land, &[(x, 400, half - 4), (x, h, half + 6)]);
        for i in -half - 20..=half + 20 {
            land.rect(b.x(x + i), 408 + i * i / 300, 1, 6, STONE);
        }
    }
    b.sweep(&[(c, h - 262, 5), (c + 6, h - 220, 8), (c - 6, h - 180, 9), (c, 360, 12)], 3.0, |x, y| {
        if land.mat(x, y) == GROUND {
            land.set(x, y, MAGMA);
        }
    });
    let x = b.x(c);
    let y = b.floor(land, x, h - 300).unwrap_or(h - 268);
    land.spots.push((Spot::Vent, x, y - 2));
    land.spots.push((Spot::Spring, x, y));
    for x in [c - 270, c + 276, c - 66] {
        spring(land, b, x, 200);
    }
    for x in [c - 156, c + 178] {
        dead_tree(land, d, b, x, 100);
    }
}

/// Um respiro de vapor no chão da coluna `x`, contando de `from` para baixo.
fn spring(land: &mut Land, b: Brush, x: i32, from: i32) {
    let x = b.x(x);
    if let Some(y) = b.floor(land, x, from) {
        land.spots.push((Spot::Spring, x, y));
    }
}

/// Um templo numa chapada, com uma cripta embaixo. Devolve de onde sai a ponte.
fn temple(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let tall = d.int(176, 200);
    let (x0, x1) = (end - 262, end - 86);
    b.skyline(land, &[(26, 58), (70, 96), (x0 - 40, tall - 10), (x0, tall), (x1, tall), (x1 + 34, tall - 6), (end - 24, 96), (end, 40)], true, d);
    let y = h - tall;
    // o pátio, reto
    let (a, z) = (x0 + 6, x1 - 6);
    let flat = |land: &mut Land, x: i32, y: i32, w: i32, h: i32, m: u8| land.rect(b.x(x).min(b.x(x + w - 1)), y, w, h, m);
    flat(land, a, y - 70, z - a, 70, 0);
    flat(land, a, y, z - a, 5, STONE);
    flat(land, a, y + 5, z - a, 7, GROUND);
    // o salão: a parede do fundo cheia de colunas, aberto dos dois lados
    let (l, r) = (x0 + 34, x1 - 34);
    flat(land, l, y - 38, r - l, 38, BACK);
    for x in (l..r - 6).step_by(21) {
        flat(land, x, y - 38, 6, 38, SAIL);
        flat(land, x - 1, y - 3, 8, 3, SAIL);
        flat(land, x - 1, y - 38, 8, 3, SAIL);
    }
    flat(land, l - 10, y - 46, r - l + 20, 8, STONE);
    let mid = (l + r) / 2;
    let half = (r - l) / 2 + 6;
    for k in 0..22 {
        flat(land, mid - half * (22 - k) / 22, y - 47 - k, 2 * half * (22 - k) / 22, 1, if k < 3 || (k / 4) % 2 == 0 { STONE } else { GROUND });
    }
    // degraus até o telhado e um pilar caído
    flat(land, l - 27, y - 23, 12, 23, STONE);
    flat(land, z - 34, y - 9, 28, 9, STONE);
    // a cripta
    let low = y + d.int(66, 80);
    b.burrow(land, &[(44, h - 84, 13), (x0 - 20, low + 6, 13), (x0 + 50, low, 22), (mid, low - 4, 28), (x1 - 40, low, 22), (x1 + 20, low + 4, 13), (end - 10, h - 78, 14)]);
    let x = b.x(mid);
    if let Some(y) = b.floor(land, x, low) {
        // o sarcófago
        land.rect(x - 16, y - 9, 32, 9, STONE);
        land.rect(x - 13, y - 12, 26, 3, METAL);
        land.rect(x - 2, y - 12, 4, 3, RED);
    }
    spring(land, b, 62, 300);
    (x1 + 20, y + 4)
}

/// Um pico de obsidiana dobrado por cima de um abrigo.
fn hook(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let (p, t) = (end - d.int(196, 226), d.int(170, 196));
    b.skyline(land, &[(26, 56), (74, 104), (p - 86, 150), (p - 30, h - t - 34), (p, h - t - 8), (p + 28, 190), (p + 66, 86), (end - 30, 92), (end, 40)], true, d);
    let tip = p + d.int(116, 140);
    b.fill(land, &[(p - 4, t + 40, 32), (p + 52, t + 26, 25), (tip, t + 30, 15)]);
    b.open(land, &[(p + 112, h - 120, 26), (p + 78, h - 118, 24), (p + 58, h - 112, 14)]);
    // escada em caracol por dentro do pico
    b.burrow(land, &[(p + 66, h - 104, 13), (p, h - 96, 14), (p - 60, h - 112, 13), (p - 106, h - 128, 14)]);
    b.burrow(land, &[(p - 40, h - 106, 13), (p - 8, h - 150, 13), (p + 14, h - 196, 13), (p - 30, h - 232, 13), (p - 72, h - 236, 14)]);
    // árvores secas
    for x in [d.int(48, 80), p - 116, end - 44] {
        dead_tree(land, d, b, x, h - 190);
    }
    spring(land, b, 108, 200);
    (tip - 6, t + 12)
}

/// Um bicho enorme que não saiu a tempo: dá para andar pela espinha dele.
fn bones(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let floor = d.int(92, 106);
    b.skyline(land, &[(26, 60), (72, 150), (104, 158), (148, floor + 4), (end - 150, floor), (end - 92, 170), (end - 48, 176), (end - 12, 90), (end, 40)], true, d);
    let y = h - floor;
    let (tail, neck) = (126, end - 104);
    let long = neck - tail;
    // a espinha é um arco; as costelas ficam atrás de quem passa
    let spine = |x: i32| {
        let k = (x - tail) as f32 / long as f32;
        y - 12 - (270.0 * k * (1.0 - k)) as i32
    };
    for x in tail..=neck {
        let top = spine(x);
        let thick = 5 + 2 * i32::from(x % 11 < 6);
        land.rect(b.x(x), top, 1, thick, PAPER);
        if x % 22 < 4 && x > tail + 40 && x < neck - 24 {
            let foot = b.floor(land, b.x(x), top + 12).unwrap_or(y);
            land.fill_air(b.x(x), top + thick, 1, (foot - top - thick).min(64), SAIL);
        }
    }
    // o crânio, deitado no barranco
    let (sx, sy) = (b.x(end - 74), h - 190);
    land.oval(sx, sy, 24, 17, PAPER);
    land.rect(sx - 26, sy + 6, 52, 12, PAPER);
    for k in 0..5 {
        land.rect(sx - 22 + k * 10, sy + 18, 4, 5, PAPER);
    }
    land.oval(b.x(end - 80), sy - 2, 6, 6, DARK);
    land.oval(b.x(end - 62), sy - 2, 5, 5, DARK);
    b.burrow(land, &[(48, h - 96, 13), (100, h - 100, 13), (150, h - floor - 6, 14)]);
    b.burrow(land, &[(end - 142, h - floor - 8, 14), (end - 84, h - 92, 14), (end - 24, h - 82, 14)]);
    for x in [d.int(180, 210), end - 190] {
        dead_tree(land, d, b, x, y - 24);
    }
    spring(land, b, (tail + neck) / 2, y - 30);
    (end - 60, sy - 16)
}

fn dead_tree(land: &mut Land, d: &mut Dice, b: Brush, x: i32, from: i32) {
    let x = b.x(x);
    let Some(y) = b.floor(land, x, from) else { return };
    let tall = d.int(20, 28);
    land.fill_air(x - 1, y - tall, 3, tall + 3, WOOD);
    land.fill_air(x - 9, y - tall + 7, 9, 2, WOOD);
    land.fill_air(x - 9, y - tall + 1, 2, 7, WOOD);
    land.fill_air(x + 2, y - tall + 4, 8, 2, WOOD);
    land.fill_air(x + 8, y - tall - 1, 2, 6, WOOD);
}
