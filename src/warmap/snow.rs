//! A Neve: de um lado a montanha, do outro uma geleira, um mamute congelado ou uma vila, e no meio um
//! lago de gelo fino (quebrou, é água) com o teleférico passando por cima.

use super::mass::{rough, Brush};
use super::{dome, Dice, Land, Spot, BACK, BLUE, DARK, GROUND, ICE, LEAF, METAL, PAPER, RED, STONE, VINE, WOOD};

/// Altura da beira do lago.
const SHORE: i32 = 74;

pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let h = land.h;
    let (mid, half) = (land.w / 2 + d.int(16, 56), d.int(66, 92));
    let left = [alp, twins][d.int(0, 1) as usize](land, d, b, mid - half);
    let far = land.w - 1 - mid - half;
    let right = [glacier, mammoth, village][d.int(0, 2) as usize](land, d, b.other(), far);
    // embaixo da margem é paredão: quem fura o gelo cai direto na água
    for x in [mid - half - 20, mid + half] {
        land.rect(b.x(x).min(b.x(x + 20)), h - SHORE + 14, 21, SHORE, 0);
    }
    // o lago: uma placa de gelo de margem a margem, mais fina no meio
    for x in -half - 14..=half + 14 {
        let thick = 6 + x.abs() * 5 / half;
        land.fill_air(b.x(mid + x), h - SHORE, 1, thick, ICE);
    }
    lift(land, b, left, (land.w - 1 - right.0, right.1));
    icicles(land, d);
    trees(land, d);
    for x in [d.int(60, 100), mid - half - 40, mid + half + 40, land.w - d.int(60, 100)] {
        let x = b.x(x);
        if let Some(y) = b.floor(land, x, h - 210) {
            land.spots.push((Spot::Spring, x, y));
        }
    }
}

/// A montanha: uma beirada de neve pendurada no pico e a pista que desce até a rampa na margem.
fn alp(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let (p, tall) = (d.int(206, 236), d.int(334, 356));
    b.skyline(
        land,
        &[(26, 66), (78, 128), (p - 84, 220), (p - 34, tall - 34), (p, tall), (p + 40, tall - 40), (p + 104, 206), (end - 84, 112), (end - 44, 104), (end - 22, 120), (end - 10, SHORE + 4), (end, 40)],
        true,
        d,
    );
    let t = h - tall;
    let tip = p + d.int(92, 112);
    b.fill(land, &[(p - 8, t + 32, 30), (p + 46, t + 26, 20), (tip, t + 28, 12)]);
    b.open(land, &[(p + 96, t + 66, 24), (p + 66, t + 68, 22), (p + 50, t + 74, 12)]);
    // a gruta grande embaixo e a galeria que sobe em zigue-zague até o lado de fora
    b.burrow(land, &[(end - 70, h - 112, 14), (p + 110, h - 92, 16), (p + 10, h - 100, 34), (p - 60, h - 94, 22), (60, h - 102, 14)]);
    b.burrow(land, &[(p - 10, h - 118, 14), (p + 56, h - 158, 13), (p, h - 198, 13), (p - 56, h - 222, 13), (p - 104, h - 222, 15)]);
    b.burrow(land, &[(p + 56, h - 158, 13), (p + 122, h - 178, 15)]);
    (tip - 6, t + 14)
}

/// Dois picos com uma sela no meio e uma ponte de gelo entre eles.
fn twins(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let (p, q) = (d.int(146, 166), d.int(318, 338));
    let (a, c) = (d.int(276, 300), d.int(322, 346));
    b.skyline(
        land,
        &[(26, 66), (76, 146), (p - 30, a - 26), (p, a), (p + 30, a - 30), (p + 74, 168), (q - 74, 164), (q - 34, c - 44), (q, c), (q + 34, c - 40), (q + 84, 190), (end - 72, 108), (end - 12, SHORE + 6), (end, 40)],
        true,
        d,
    );
    // a ponte: sai do pico menor e bate no meio do maior
    let (y0, y1) = (h - a + 22, h - c + 84);
    let (x0, x1) = (p + 14, q - 14);
    for x in x0..=x1 {
        let k = x - x0;
        let n = x1 - x0;
        let y = y0 + (y1 - y0) * k / n - 40 * k * (n - k) / (n * n);
        land.fill_air(b.x(x), y, 1, 9 + 12 * (2 * k - n).abs() / n, ICE);
    }
    b.burrow(land, &[(end - 60, h - 108, 14), (q + 20, h - 96, 20), (q - 60, h - 92, 26), ((p + q) / 2, h - 98, 24), (p - 20, h - 92, 18), (58, h - 104, 14)]);
    b.burrow(land, &[(q - 30, h - 104, 13), (q + 26, h - 146, 13), (q - 14, h - 186, 13), (q - 74, h - 180, 15)]);
    b.burrow(land, &[(p - 10, h - 100, 13), (p + 26, h - 134, 13), (p - 12, h - 172, 13), (p - 60, h - 182, 15)]);
    (q + 6, h - c + 4)
}

/// Uma geleira cortada por fendas, com uma gruta de gelo azul embaixo.
fn glacier(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let tall = d.int(226, 248);
    let e = end - d.int(120, 136);
    b.skyline(land, &[(26, 66), (72, 150), (116, tall - 20), (170, tall), (e - 40, tall + 16), (e - 6, tall + 8), (e + 24, 140), (end - 54, 108), (end - 12, SHORE + 6), (end, 40)], true, d);
    // a beira para fora
    b.fill(land, &[(e - 50, h - tall + 10, 24), (e + 8, h - tall + 6, 14)]);
    let y = h - 112;
    b.burrow(land, &[(end - 50, h - 108, 14), (e - 20, h - 96, 18), (e - 90, y, 34), (170, y + 6, 32), (110, h - 100, 18), (56, h - 104, 14)]);
    // fendas em zigue-zague: um lado delas sempre dá para subir
    for (x, side) in [(e - 86, 1), (d.int(168, 182), -1)] {
        b.burrow(land, &[(x + side * 10, y - 10, 13), (x - side * 26, y - 46, 12), (x + side * 10, y - 84, 12), (x - side * 16, h - tall + 14, 14), (x - side * 22, h - tall - 14, 16)]);
        let (x, y) = (x - side * 20, h - tall - 6);
        for dx in -26..=26 {
            for y in y - 14..y + 34 {
                if land.mat(b.x(x + dx), y) == BACK {
                    land.set(b.x(x + dx), y, 0);
                }
            }
        }
    }
    // a capa de gelo
    for x in 100..e + 40 {
        let deep = 34 + 10 * ((x / 23) % 3);
        for y in 0..h - tall + deep {
            if land.mat(b.x(x), y) == GROUND && (land.at(b.x(x), y - 6) || y > h - tall + 6) {
                land.set(b.x(x), y, ICE);
            }
        }
    }
    (e - 20, h - tall - 12)
}

/// Um mamute inteiro dentro de um bloco de gelo, num vale entre dois morros.
fn mammoth(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let c = end - d.int(214, 236);
    let floor = d.int(150, 162);
    let peak = d.int(250, 274);
    b.skyline(
        land,
        &[(26, 66), (66, 170), (100, peak - 6), (124, peak), (c - 96, floor + 26), (c - 70, floor), (c + 70, floor), (c + 98, floor + 58), (c + 128, floor + 60), (end - 48, 104), (end - 12, SHORE + 6), (end, 40)],
        true,
        d,
    );
    let y = h - floor;
    // o bloco, de quinas cortadas, com degraus dos dois lados
    land.rect(b.x(c - 72).min(b.x(c + 72)), y - 60, 145, 60, 0);
    land.rect(b.x(c - 72).min(b.x(c + 72)), y, 145, 8, GROUND);
    for k in 0..58 {
        let half = 42 - (k - 46).max(0) / 2;
        land.rect(b.x(c) - half, y - k, 2 * half + 1, 1, ICE);
    }
    for (x, tall) in [(-62, 18), (-51, 38), (51, 38), (62, 18)] {
        land.rect(b.x(c + x) - 6, y - tall, 13, tall, ICE);
    }
    // o mamute
    let f = if b.x(1) > b.x(0) { 1 } else { -1 };
    let x = b.x(c);
    land.oval(x - 5 * f, y - 25, 21, 13, WOOD);
    land.oval(x + 12 * f, y - 36, 11, 11, WOOD);
    for dx in [-20, -8, 4] {
        land.rect(x + dx * f - 3, y - 18, 7, 16, WOOD);
    }
    for k in 0..24 {
        land.rect(x + (22 + (k / 8)) * f - 2, y - 34 + k, 4, 1, WOOD);
    }
    for k in 0..16 {
        land.rect(x + (15 + k) * f - 1, y - 24 + 12 * k * (16 - k) / 100 - k / 3, 2, 3, PAPER);
    }
    land.rect(x + 14 * f - 1, y - 39, 3, 3, DARK);
    b.burrow(land, &[(end - 40, h - 104, 14), (c + 50, h - 92, 18), (c - 30, h - 88, 24), (130, h - 96, 28), (56, h - 106, 14)]);
    b.burrow(land, &[(130, h - 112, 14), (176, h - 152, 13), (128, h - 192, 13), (74, h - 200, 15)]);
    (124, h - peak + 2)
}

/// Uma vila em degraus: cabana, iglu e a estação do teleférico.
fn village(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let (low, high) = (d.int(140, 152), d.int(218, 234));
    b.skyline(
        land,
        &[(26, 66), (60, 120), (92, high + 40), (124, high + 46), (156, high), (252, high), (282, low), (372, low), (end - 70, 100), (end - 12, SHORE + 6), (end, 40)],
        true,
        d,
    );
    let at = |x: i32, w: i32| b.x(x).min(b.x(x + w - 1));
    for (x, w, t) in [(158, 92, high), (284, 86, low)] {
        land.rect(at(x, w), h - t - 40, w, 40, 0);
        land.rect(at(x, w), h - t, w, 6, GROUND);
    }
    // a cabana: duas portas, um jirau e o telhado com neve
    let y = h - high;
    let x = 176;
    land.rect(at(x, 60), y - 34, 60, 34, BACK);
    land.rect(at(x, 4), y - 34, 4, 14, WOOD);
    land.rect(at(x + 56, 4), y - 34, 4, 14, WOOD);
    land.rect(at(x + 18, 24), y - 17, 24, 3, WOOD);
    for k in 0..18 {
        let half = 38 * (18 - k) / 18 + 2;
        let c = b.x(x + 30);
        land.rect(c - half, y - 35 - k, 2 * half + 1, 1, if k < 3 { WOOD } else { RED });
        land.rect(c - half, y - 35 - k, 5, 1, PAPER);
        land.rect(c + half - 4, y - 35 - k, 5, 1, PAPER);
    }
    land.rect(at(x + 42, 7), y - 56, 7, 12, STONE);
    // o iglu, oco e aberto dos dois lados
    let (x, y) = (b.x(326), h - low);
    dome(land, x, y + 1, 27, PAPER);
    dome(land, x, y - 1, 18, BACK);
    land.rect(x - 28, y - 13, 57, 13, BACK);
    for k in [-14, 0, 14] {
        land.rect(x + k, y - 24 + k.abs() * k.abs() / 60, 1, 8, ICE);
    }
    b.burrow(land, &[(end - 48, h - 102, 14), (330, h - 86, 18), (230, h - 96, 32), (140, h - 92, 22), (56, h - 104, 14)]);
    b.burrow(land, &[(190, h - 112, 14), (140, h - 150, 13), (96, h - 168, 13), (60, h - 164, 15)]);
    (124, h - high - 48)
}

/// O teleférico: o cabo, duas torres e as cabines. Dá para ir em cima delas.
fn lift(land: &mut Land, b: Brush, a: (i32, i32), z: (i32, i32)) {
    let tower = |land: &mut Land, (x, y): (i32, i32)| {
        land.fill_air(b.x(x) - 1, y - 26, 3, 30, METAL);
        land.fill_air(b.x(x) - 6, y - 28, 13, 3, METAL);
    };
    tower(land, a);
    tower(land, z);
    let n = z.0 - a.0;
    let at = |i: i32| a.1 - 27 + (z.1 - a.1) * i / n + 30 * i / n * (n - i) / n + 26 * i * (n - i) / (n * n);
    for i in 0..=n {
        land.fill_air(b.x(a.0 + i), at(i), 1, 1, VINE);
    }
    for (k, color) in [(1, RED), (2, BLUE), (3, RED)] {
        let i = n * k / 4;
        let (x, y) = (b.x(a.0 + i), at(i));
        let clear = (-6..44).all(|dy| (-20..=20).step_by(4).all(|dx| !land.at(x + dx, y + dy)));
        if !clear {
            continue;
        }
        land.rect(x, y, 1, 9, VINE);
        // a cabine: o teto, o chão e as pontas; o meio é aberto
        land.rect(x - 15, y + 9, 31, 3, color);
        land.rect(x - 14, y + 12, 29, 17, BACK);
        land.rect(x - 15, y + 29, 31, 5, color);
        land.rect(x - 15, y + 12, 2, 4, color);
        land.rect(x + 14, y + 12, 2, 4, color);
    }
}

/// Pingentes de gelo no teto das grutas.
fn icicles(land: &mut Land, d: &mut Dice) {
    let mut x = 60;
    while x < land.w - 60 {
        x += d.int(9, 34);
        let roofs: Vec<i32> = (40..land.h - 60).filter(|&y| land.mat(x, y - 1) == GROUND && (0..38).all(|k| land.mat(x, y + k) == BACK)).collect();
        for y in roofs {
            let long = d.int(5, 13);
            for k in 0..long {
                let half = (long - k) / 4;
                land.rect(x - half, y - 1 + k, 2 * half + 1, 1, ICE);
            }
        }
    }
}

/// Pinheiros e bonecos de neve, só no plano.
fn trees(land: &mut Land, d: &mut Dice) {
    let earth = |land: &Land, x: i32, y: i32| {
        // (longe da boca das grutas)
        let hole = (-24..=24).step_by(4).any(|dx| (-24..=16).step_by(4).any(|dy| land.mat(x + dx, y + dy) == BACK));
        !hole && (0..12).all(|k| land.mat(x, y + k) == GROUND)
    };
    let mut x = 40;
    let mut n = d.int(0, 5);
    while x < land.w - 60 {
        x += d.int(26, 58);
        let feet: Vec<i32> = [0, -8, 8].iter().filter_map(|k| land.top(x + k).filter(|&y| earth(land, x + k, y))).collect();
        let [y, l, r] = feet[..] else { continue };
        if y < 44 || (l - y).abs() > 6 || (r - y).abs() > 6 {
            continue;
        }
        n += 1;
        if n % 6 == 0 {
            land.oval(x, y - 5, 7, 7, PAPER);
            land.oval(x, y - 16, 5, 5, PAPER);
            land.rect(x - 5, y - 22, 11, 2, DARK);
            land.rect(x - 3, y - 27, 7, 5, DARK);
            land.rect(x - 4, y - 12, 9, 2, RED);
            continue;
        }
        land.rect(x - 1, y - 6, 3, 8, WOOD);
        for k in 0..3 {
            land.peak(x, y - 32 + k * 8, 5 + k * 3, 11, LEAF);
            land.rect(x - 1 - k, y - 32 + k * 8, 3 + 2 * k, 2, PAPER);
        }
    }
}
