//! A Lua: de um lado a base (ou o cânion), do outro o disco voador que caiu (ou a gruta de cristal), e no
//! meio um asteroide. Um buraco de minhoca liga a gruta mais funda ao alto do asteroide.

use super::mass::{rough, Brush};
use super::{Dice, Land, Spot, BACK, BLUE, DARK, GROUND, ICE, LEAF, METAL, PANE, PAPER, RED, STONE};

pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let (mid, half) = (land.w / 2 + d.int(-24, 24), d.int(48, 62));
    let far = land.w - 1 - mid - half;
    let deep = [base, canyon][d.int(0, 1) as usize](land, d, b, mid - half);
    [saucer, crystals][d.int(0, 1) as usize](land, d, b.other(), far);
    girder(land, b, mid, half);
    let top = asteroid(land, d, b, mid);
    for (x, y) in [deep, top] {
        let x = b.x(x);
        if let Some(y) = b.floor(land, x, y) {
            land.spots.push((Spot::Portal, x, y));
        }
    }
}

/// Uma cratera na encosta, com a borda levantada.
fn crater(land: &mut Land, b: Brush, x: i32, r: i32) {
    let Some(y) = land.top(b.x(x)) else { return };
    b.fill(land, &[(x - r, y + 4, 5), (x - r + 5, y + 5, 6)]);
    b.fill(land, &[(x + r, y + 4, 5), (x + r - 5, y + 5, 6)]);
    b.open(land, &[(x - r / 3, y - r / 2, r * 3 / 4), (x + r / 3, y - r / 2, r * 3 / 4)]);
}

/// O canto esquerdo de uma caixa que vai de `x` a `x + w` antes de espelhar.
fn at(b: Brush, x: i32, w: i32) -> i32 {
    b.x(x).min(b.x(x + w - 1))
}

/// A base: a estufa e a antena em cima, os quartos de metal embaixo e o foguete do lado.
fn base(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let tall = d.int(196, 212);
    let x0 = d.int(196, 216);
    b.skyline(land, &[(26, 66), (74, 150), (110, 214), (150, 230), (x0, tall), (x0 + 210, tall), (x0 + 246, 150), (end - 60, 128), (end - 20, 116), (end, 60)], true, d);
    crater(land, b, end - 62, 24);
    let y = h - tall;
    land.rect(at(b, x0 + 4, 202), y - 60, 202, 60, 0);
    land.rect(at(b, x0 + 4, 202), y, 202, 5, METAL);
    // a estufa: vidro com armação, aberta dos dois lados
    let c = b.x(x0 + 62);
    for k in 0..46 {
        let half = ((46 * 46 - k * k) as f32).sqrt() as i32;
        land.rect(c - half, y - k, 2 * half + 1, 1, PANE);
        for dx in [-half, half - 2] {
            land.rect(c + dx, y - k, 3, 1, if k < 14 { PANE } else { METAL });
        }
    }
    land.rect(c - 19, y - 45, 39, 3, METAL);
    // (alface: baixinha, para passar por cima)
    for dx in [-30, -16, -2, 12] {
        land.rect(c + dx, y - 2, 9, 2, LEAF);
        land.rect(c + dx + 2, y - 4, 5, 2, LEAF);
    }
    // o foguete, na plataforma dele
    let r = b.x(x0 + 158);
    land.spots.push((Spot::Rocket, r, y));
    for k in 0..4 {
        land.rect(at(b, x0 + 186, 14), y - 12 - k * 16, 14, 3, METAL);
        land.rect(at(b, x0 + 196, 3), y - 24 - k * 16, 3, 24, METAL);
    }
    // os quartos: dois andares ligados por uma rampa, com porta para os dois lados
    let (u, v) = (y + 48, y + 96);
    b.burrow(land, &[(42, v - 16, 15), (130, v - 11, 13), (x0 + 6, v - 11, 13)]);
    b.burrow(land, &[(x0 + 190, v - 11, 13), (end - 90, h - 106, 14), (end - 20, h - 100, 15)]);
    b.burrow(land, &[(x0 + 200, u - 11, 13), (x0 + 252, u - 12, 16)]);
    for (floor, x, w) in [(u, x0 + 10, 192), (v, x0 - 2, 200)] {
        land.rect(at(b, x, w), floor - 28, w, 32, METAL);
        land.rect(at(b, x, w), floor - 24, w, 24, PANE);
        for k in 0..w / 48 {
            // as luzes e as divisórias, que só tapam a metade de cima
            land.rect(at(b, x + 20 + k * 48, 10), floor - 24, 10, 2, [BLUE, PAPER][k as usize % 2]);
            land.rect(at(b, x + 44 + k * 48, 3), floor - 24, 3, 7, METAL);
        }
    }
    for k in 0..52 {
        // a rampa de um andar para o outro
        let x = x0 + 90 + k;
        land.rect(b.x(x), v - 24 - 6, 1, 6, if k < 40 { PANE } else { METAL });
        land.rect(b.x(x), u + 1 + k - 1, 1, (v - u - k).max(0), if k % 6 < 2 { DARK } else { METAL });
        land.rect(b.x(x), u - 1, 1, k + 1, PANE);
    }
    // a escotilha da estufa para o andar de cima
    land.rect(at(b, x0 + 96, 16), y, 16, u - y - 24, PANE);
    land.rect(at(b, x0 + 96, 3), y + 5, 3, 14, METAL);
    // a antena
    let (x, y) = (b.x(140), h - 230);
    land.fill_air(x - 1, y - 30, 3, 40, METAL);
    for k in 0..12 {
        let half = 13 - k * k / 12;
        land.fill_air(x - half, y - 30 - 11 + k, 2 * half + 1, 1, PAPER);
        land.rect(x - (half - 3).max(0), y - 43 + k, 2 * (half - 3).max(0) + 1, 1, 0);
    }
    land.fill_air(x, y - 48, 1, 12, METAL);
    land.fill_air(x - 1, y - 50, 3, 3, RED);
    (b.x(b.x(x0 + 30)), v - 20)
}

/// O cânion: dois paredões ligados por um arco de pedra, com o jipe e a bandeira embaixo.
fn canyon(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let (l, r) = (d.int(256, 280), d.int(268, 292));
    let (p, q) = (d.int(140, 156), d.int(396, 414));
    b.skyline(
        land,
        &[(26, 66), (76, 170), (p - 30, l - 10), (p, l), (p + 44, l - 6), (p + 66, 128), (q - 66, 122), (q - 40, r - 10), (q, r), (q + 28, r - 14), (q + 66, 150), (end - 20, 112), (end, 60)],
        true,
        d,
    );
    let m = (p + q) / 2;
    b.fill(land, &[(p + 34, h - l + 18, 19), (m, h - l - 18, 14), (q - 34, h - r + 18, 19)]);
    let y = h - 125;
    // o jipe e a bandeira
    if let Some(y) = b.floor(land, b.x(m - 22), y - 60) {
        let x = b.x(m - 22);
        land.rect(x - 16, y - 12, 33, 6, METAL);
        land.rect(x - 14, y - 22, 3, 10, METAL);
        land.rect(x - 14, y - 24, 22, 3, PAPER);
        for dx in [-12, 0, 12] {
            land.oval(x + dx, y - 4, 4, 4, DARK);
        }
    }
    if let Some(y) = b.floor(land, b.x(m + 36), y - 60) {
        let x = b.x(m + 36);
        land.fill_air(x, y - 30, 2, 32, METAL);
        land.fill_air(x + 2, y - 30, 17, 11, RED);
        land.fill_air(x + 5, y - 27, 3, 3, DARK);
        land.fill_air(x + 12, y - 27, 3, 3, DARK);
    }
    b.burrow(land, &[(54, h - 104, 15), (p - 20, h - 96, 20), (m - 60, h - 78, 18), (m, h - 72, 24), (q - 40, h - 82, 18), (end - 60, h - 88, 16), (end - 16, h - 92, 15)]);
    b.burrow(land, &[(p - 10, h - 104, 14), (p + 24, h - 150, 14), (p - 10, h - 194, 14), (p - 60, h - 206, 16)]);
    b.burrow(land, &[(q + 10, h - 96, 14), (q - 16, h - 146, 14), (q + 14, h - 190, 14), (q + 62, h - 196, 16)]);
    // as portas do fundo do cânion
    b.burrow(land, &[(p + 22, h - 150, 13), (p + 84, h - 136, 14)]);
    b.burrow(land, &[(q - 14, h - 146, 13), (q - 84, h - 134, 14)]);
    pad(land, b, end - 36, h - 180);
    (m, h - 80)
}

/// A plataforma do foguete.
fn pad(land: &mut Land, b: Brush, x: i32, from: i32) {
    let x = b.x(x);
    let Some(y) = b.floor(land, x, from) else { return };
    land.rect(x - 17, y - 58, 35, 58, 0);
    land.rect(x - 17, y, 35, 5, METAL);
    land.spots.push((Spot::Rocket, x, y));
}

/// O disco voador, torto, enfiado na cratera que ele abriu.
fn saucer(land: &mut Land, d: &mut Dice, b: Brush, end: i32) {
    let h = land.h;
    let c = end - d.int(236, 262);
    let peak = d.int(262, 288);
    b.skyline(
        land,
        &[(26, 66), (70, 176), (104, peak), (140, peak - 8), (c - 104, 176), (c - 66, 132), (c + 40, 124), (c + 90, 168), (c + 124, 176), (c + 164, 128), (end - 30, 112), (end, 60)],
        true,
        d,
    );
    let y = h - 158;
    let lean = |dx: i32| y - dx / 6;
    for dx in -88..=88i32 {
        let k = 1.0 - (dx * dx) as f32 / (88.0 * 88.0);
        let (up, down) = ((17.0 * k.sqrt()) as i32, (21.0 * k.sqrt()) as i32);
        let (x, y) = (b.x(c + dx), lean(dx));
        land.rect(x, y - up, 1, up + down + 1, METAL);
        if (dx + 88) % 22 < 5 {
            land.rect(x, y + down - 4, 1, 3, if (dx + 88) % 44 < 22 { RED } else { BLUE });
        }
        if dx.abs() < 74 {
            // a cabine de comando, com o chão reto
            land.rect(x, y - up + 5, 1, up + 7, PANE);
        }
    }
    // a cúpula de vidro
    for dx in -34..=34i32 {
        let up = ((34 * 34 - dx * dx) as f32).sqrt() as i32;
        let (x, y) = (b.x(c + dx), lean(dx) - 13);
        land.rect(x, y - up, 1, up, PANE);
        land.rect(x, y - up - 2, 1, if up < 12 { up + 2 } else { 4 }, ICE);
        if dx.abs() < 26 {
            land.rect(x, y, 1, 4, PANE);
        }
    }
    // rasgos no casco: um de cada lado e um na cúpula
    for (x, y, r) in [(c - 76, lean(-76), 15), (c + 76, lean(76) - 2, 15), (c + 16, lean(16) - 44, 13)] {
        b.sweep(&[(x, y, r)], 0.0, |x, y| {
            if matches!(land.mat(x, y), METAL | ICE | GROUND) {
                land.set(x, y, 0);
            }
        });
    }
    // o painel de comando
    let x = b.x(c - 30);
    let f = lean(-30) + 11;
    land.rect(x - 5, f - 6, 11, 7, DARK);
    land.rect(x - 3, f - 5, 3, 2, LEAF);
    land.rect(x + 1, f - 5, 3, 2, RED);
    b.burrow(land, &[(52, h - 100, 15), (120, h - 90, 26), (c - 40, h - 82, 18), (c + 40, h - 80, 18), (c + 130, h - 92, 24), (end - 16, h - 90, 15)]);
    b.burrow(land, &[(116, h - 108, 14), (150, h - 154, 14), (112, h - 196, 14), (60, h - 196, 16)]);
    crater(land, b, 122, 17);
}

/// A gruta de cristal: um salão enorme com pontas azuis no chão e no teto.
fn crystals(land: &mut Land, d: &mut Dice, b: Brush, end: i32) {
    let h = land.h;
    let (tall, c) = (d.int(280, 300), end - d.int(262, 288));
    b.skyline(
        land,
        &[(26, 66), (72, 156), (c - 120, tall - 50), (c - 60, tall), (c + 20, tall - 6), (c + 70, tall - 34), (c + 130, 190), (c + 180, 140), (end - 30, 114), (end, 60)],
        true,
        d,
    );
    b.burrow(land, &[(50, h - 102, 15), (c - 90, h - 104, 30), (c - 20, h - 130, 58), (c + 50, h - 120, 48), (c + 130, h - 94, 24), (end - 14, h - 92, 15)]);
    b.burrow(land, &[(c + 50, h - 160, 15), (c + 100, h - 172, 14), (c + 192, h - 158, 16)]);
    b.burrow(land, &[(c - 50, h - 168, 15), (c - 92, h - 204, 14), (c - 148, h - 206, 16)]);
    // uma prateleira no meio do salão
    b.sweep(&[(c - 32, h - 122, 4), (c + 6, h - 126, 6), (c + 40, h - 120, 4)], 1.0, |x, y| land.set(x, y, ICE));
    let shard = |land: &mut Land, d: &mut Dice, x: i32, y: i32, up: i32| {
        let (long, wide, lean) = (d.int(13, 26), d.int(3, 5), d.int(-6, 6));
        let color = if d.rng.chance(0.3) { BLUE } else { ICE };
        for k in -4..long {
            let half = wide * (long - k) / long;
            for dx in -half..=half {
                let (x, y) = (x + lean * k / long + dx, y - up * k);
                if land.mat(x, y) == BACK || land.mat(x, y) == 0 {
                    land.set(x, y, color);
                }
            }
        }
    };
    for i in 0..8 {
        let x = b.x(c - 112 + i * 34 + d.int(-9, 9));
        let roof = (h - 200..h - 60).find(|&y| land.at(x, y - 1) && land.mat(x, y) == BACK);
        let floor = (h - 120..h - 40).rev().find(|&y| land.at(x, y) && land.mat(x, y - 1) == BACK);
        if let Some(y) = roof.filter(|_| i % 3 != 1) {
            shard(land, d, x, y - 1, -1);
        }
        if let Some(y) = floor.filter(|_| i % 3 == 1) {
            shard(land, d, x, y, 1);
        }
    }
    for x in [c - 54, c + 116, 96] {
        crater(land, b, x, d.int(13, 19));
    }
}

/// A viga da ponte que não ficou pronta: dá para ir de um lado ao outro com um pulo.
fn girder(land: &mut Land, b: Brush, mid: i32, half: i32) {
    let y = land.h - 106;
    for dx in -half - 24..=half + 24 {
        if dx.abs() < 20 {
            continue;
        }
        let x = b.x(mid + dx);
        land.fill_air(x, y, 1, 3, METAL);
        land.fill_air(x, y + 11, 1, 2, METAL);
        let k = (dx + 200).rem_euclid(12);
        land.fill_air(x, y + 3 + (k - 6).abs(), 1, 3, STONE);
    }
}

/// O asteroide do meio, furado. Devolve o alto dele.
fn asteroid(land: &mut Land, d: &mut Dice, b: Brush, mid: i32) -> (i32, i32) {
    let y = d.int(150, 176);
    b.fill(land, &[(mid - 62, y + 6, 24), (mid - 14, y, 38), (mid + 30, y + 2, 34), (mid + 66, y + 8, 18)]);
    b.burrow(land, &[(mid - 84, y - 2, 13), (mid - 20, y + 6, 14), (mid + 30, y + 4, 14), (mid + 84, y, 13)]);
    // pedras soltas: para quem vai subindo de pulo em pulo
    let side = if d.rng.chance(0.5) { 1 } else { -1 };
    for (dx, up, r) in [(84, 112, 9), (112, 66, 10), (92, 20, 8), (-122, -24, 7), (-104, 40, 11)] {
        let (x, y) = (b.x(mid + side * dx), y + up);
        land.oval(x, y, r + 5, r, STONE);
        land.oval(x + r / 2, y - r / 4, 3, 2, DARK);
    }
    (mid + 4, 60)
}
