//! O Queijo: de um lado o queijo inteiro (faltando uma fatia) ou um bloco cheio de furos, do outro uma
//! fatia gigante, a casa do rato ou o ralador. No meio, uma faca de ponte e um espeto de azeitonas lá em cima.

use super::mass::{rough, Brush};
use super::{Dice, Land, Spot, BACK, BLUE, DARK, DESK, GROUND, LEAF, METAL, PANE, PAPER, RED, WOOD};

/// Raio do queijo inteiro.
const WHEEL: i32 = 164;

pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let h = land.h;
    let (mid, half) = (land.w / 2 + d.int(-16, 16), d.int(48, 62));
    let far = land.w - 1 - mid - half;
    let a = [wheel, block][d.int(0, 1) as usize](land, d, b, mid - half);
    let z = [slice, house, grater][d.int(0, 2) as usize](land, d, b.other(), far);
    b.cliffs(land, mid - half, mid + half, h - 78);
    knife(land, b, mid, half);
    skewer(land, b, a, (land.w - 1 - z.0, z.1));
    for x in [d.int(44, 60), mid - half - 26, mid + half + 26, land.w - d.int(44, 60)] {
        let x = b.x(x);
        if let Some(y) = b.floor(land, x, h - 200) {
            land.spots.push((Spot::Spring, x, y));
        }
    }
}

/// Furo redondo, com o fundo à vista.
fn hole(land: &mut Land, b: Brush, x: i32, y: i32, r: i32) {
    b.burrow(land, &[(x, y, r)]);
}

/// Furos pequenos, de enfeite, longe das bordas.
fn pores(land: &mut Land, d: &mut Dice, b: Brush, (x0, x1): (i32, i32), n: i32) {
    for _ in 0..n {
        let (x, y, r) = (d.int(x0, x1), d.int(land.h - 330, land.h - 24), d.int(3, 8));
        let inside = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|(dx, dy)| land.mat(b.x(x + dx * (r + 9)), y + dy * (r + 9)) == GROUND);
        if inside {
            hole(land, b, x, y, r);
        }
    }
}

/// O queijo inteiro, com casca de cera, sem uma fatia: a boca é uma rampa.
fn wheel(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let (c, cy) = (26 + WHEEL + d.int(56, 74), h - d.int(150, 160));
    b.skyline(land, &[(26, 64), (56, 92), (c - 100, 108), (c + 100, 108), (end - 50, d.int(112, 130)), (end - 14, 96), (end, 60)], true, d);
    for dy in -WHEEL..=WHEEL {
        for dx in -WHEEL..=WHEEL {
            let far = dx * dx + dy * dy;
            // a fatia que falta: entre uma rampa suave e um corte quase em pé
            let gone = dy < 0 && -dy * 20 > dx * 10 && dx * 10 > -dy * 2;
            if far <= WHEEL * WHEEL && cy + dy < h {
                let m = if far > (WHEEL - 6) * (WHEEL - 6) { RED } else { GROUND };
                land.set(b.x(c + dx), cy + dy, if gone { 0 } else { m });
            }
        }
    }
    let tube = |land: &mut Land, dots: &[(i32, i32, i32)]| {
        b.sweep(dots, 2.0, |x, y| {
            if matches!(land.mat(x, y), GROUND | RED) {
                land.set(x, y, BACK);
            }
        });
    };
    // embaixo, de fora a fora, passando por um salão
    tube(land, &[(c - WHEEL - 6, h - 126, 16), (c - 96, h - 112, 18), (c - 10, h - 112, 32), (c + 90, h - 112, 18), (c + WHEEL + 6, h - 130, 17)]);
    // do salão para a boca, e pela esquerda até o alto
    tube(land, &[(c + 20, h - 124, 14), (c + 54, cy - 10, 14), (c + 42, cy - 34, 16)]);
    tube(land, &[(c - 30, h - 124, 14), (c - 84, cy + 2, 14), (c - 34, cy - 42, 14), (c - 88, cy - 82, 14), (c - 142, cy - 92, 17)]);
    for (x, y, r) in [(c - 108, cy - 40, 13), (c + 104, cy + 8, 14), (c - 26, cy - 108, 17), (c - 120, cy + 74, 10)] {
        hole(land, b, x, y, r);
    }
    pores(land, d, b, (40, end - 20), 26);
    (c - 6, cy - WHEEL + 2)
}

/// Um bloco com furos enormes, um puxando o outro.
fn block(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let tall = d.int(292, 314);
    b.skyline(land, &[(26, 64), (60, 120), (92, 196), (112, 206), (154, tall - 6), (178, tall), (326, tall + 4), (348, tall - 12), (376, 200), (404, 178), (end - 50, 118), (end - 14, 96), (end, 60)], true, d);
    // os furos grandes, vazados: dá para ver (e atirar) do outro lado
    let big = [(192, 120, 34), (262, 142, 40), (330, 118, 32), (170, 204, 28), (232, 226, 30), (302, 222, 33), (256, 280, 20)];
    let place = big.map(|(x, y, r)| (x + d.int(-7, 7), h - y, r + d.int(-3, 3)));
    let [a, c, e, l, m, r, top] = place;
    let low = |p: (i32, i32, i32), r: i32| (p.0, p.1 + p.2 - r - 3, r);
    b.burrow(land, &[(48, h - 98, 15), low(a, 14), low(c, 15), low(e, 14), (end - 60, h - 98, 15), (end - 20, h - 96, 15)]);
    b.burrow(land, &[low(a, 13), (150, h - 160, 13), low(l, 14), (106, h - 198, 16)]);
    b.burrow(land, &[low(l, 13), low(m, 14), low(r, 14), (382, h - 196, 17)]);
    b.burrow(land, &[low(m, 13), low(top, 13), (308, h - 274, 13), (364, h - 262, 18)]);
    for (x, y, r) in place {
        b.sweep(&[(x, y, r)], 2.0, |x, y| land.set(x, y, if r > 30 { 0 } else { BACK }));
    }
    pores(land, d, b, (40, end - 20), 30);
    (300, h - tall - 2)
}

/// Uma fatia gigante: a ladeira toda mordida, e a casca de cera do lado de fora.
fn slice(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let tall = d.int(300, 322);
    let x0 = d.int(78, 92);
    b.skyline(land, &[(26, 64), (x0 + 10, 104), (end - 40, 112), (end - 14, 96), (end, 60)], true, d);
    for x in x0..end - 24 {
        let top = tall - (tall - 108) * (x - x0) / (end - 24 - x0);
        land.rect(b.x(x), h - top, 1, top, GROUND);
        if x < x0 + 6 {
            land.rect(b.x(x), h - top, 1, top - 100, RED);
        }
    }
    // a ponta de cima passa da casca
    b.fill(land, &[(x0 + 20, h - tall + 16, 13), (x0 - 26, h - tall + 14, 8)]);
    let slope = |x: i32| h - tall + (tall - 108) * (x - x0) / (end - 24 - x0);
    for (k, r) in [(28, 22), (52, 17), (74, 20)] {
        let x = x0 + (end - x0) * k / 100 + d.int(-10, 10);
        b.open(land, &[(x, slope(x) - r / 3, r)]);
    }
    let tube = |land: &mut Land, dots: &[(i32, i32, i32)]| {
        b.sweep(dots, 2.0, |x, y| {
            if matches!(land.mat(x, y), GROUND | RED) {
                land.set(x, y, BACK);
            }
        });
    };
    tube(land, &[(x0 - 14, h - 116, 16), (x0 + 60, h - 104, 18), (x0 + 140, h - 100, 30), (x0 + 230, h - 96, 24), (end - 70, h - 98, 15), (end - 16, h - 102, 16)]);
    tube(land, &[(x0 + 120, h - 112, 14), (x0 + 60, h - 158, 14), (x0 + 112, h - 200, 15), (x0 + 172, h - 214, 15)]);
    tube(land, &[(x0 + 112, h - 200, 14), (x0 + 52, h - 232, 14), (x0 - 12, h - 236, 17)]);
    for (x, y, r) in [(x0 + 34, h - 196, 12), (x0 + 188, h - 160, 17), (x0 + 60, h - 276, 11)] {
        hole(land, b, x, y, r);
    }
    pores(land, d, b, (40, end - 20), 26);
    (x0 + 26, h - tall + 4)
}

/// A casa do rato: três cômodos dentro do queijo, com porta, cama e relógio.
fn house(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let tall = d.int(272, 292);
    b.skyline(land, &[(26, 64), (64, 130), (96, tall - 8), (120, tall), (290, tall - 4), (312, tall - 16), (344, 182), (396, 170), (end - 50, 116), (end - 14, 96), (end, 60)], true, d);
    // cômodo: arredondado em cima, assoalho embaixo
    let room = |land: &mut Land, x: i32, y: i32, w: i32, tall: i32| {
        for k in 0..tall {
            let cut = (k - tall + 12).max(0);
            let cut = cut * cut / 12;
            land.rect(b.left(x + cut, w - 2 * cut), y - 1 - k, w - 2 * cut, 1, BACK);
        }
        land.rect(b.left(x, w), y, w, 4, WOOD);
    };
    let (low, up) = (h - 92, h - 176);
    b.burrow(land, &[(42, h - 104, 15), (116, low - 13, 13)]);
    b.burrow(land, &[(290, low - 13, 13), (end - 60, h - 104, 14), (end - 16, h - 102, 15)]);
    b.burrow(land, &[(110, up - 14, 14), (58, up - 6, 16)]);
    b.burrow(land, &[(270, up - 14, 14), (330, up - 12, 16)]);
    room(land, 100, low, 200, 46);
    room(land, 112, up, 82, 42);
    room(land, 206, up, 78, 42);
    b.burrow(land, &[(186, up - 13, 13), (214, up - 13, 13)]);
    // a escada entre os andares
    b.sweep(&[(226, up - 10, 12), (238, up + 24, 13), (222, low - 20, 13)], 0.0, |x, y| {
        if matches!(land.mat(x, y), GROUND | WOOD) {
            land.set(x, y, BACK);
        }
    });
    for (k, dx) in [(0, 0), (1, 13), (2, 26), (3, 39)] {
        land.rect(b.left(196 + dx, 15), low - 14 - k * 15, 15, 14 * i32::from(k == 0) + 3, WOOD);
    }
    // a cama de caixa de fósforos, o quadro, o relógio
    land.rect(b.left(124, 34), up - 6, 34, 6, BLUE);
    land.rect(b.left(124, 9), up - 9, 9, 3, PAPER);
    land.rect(b.left(160, 18), up - 32, 18, 12, PANE);
    land.rect(b.left(254, 14), low - 34, 14, 14, PANE);
    land.rect(b.left(128, 30), low - 9, 30, 3, DESK);
    land.rect(b.left(142, 3), low - 6, 3, 6, DESK);
    // a porta da frente, no alto
    b.burrow(land, &[(152, up - 34, 13), (190, up - 70, 13), (246, up - 78, 14), (304, up - 74, 17)]);
    pores(land, d, b, (40, end - 20), 30);
    (252, h - tall - 2)
}

/// O ralador em cima de um queijo: por dentro dele se sobe de degrau em degrau.
fn grater(land: &mut Land, d: &mut Dice, b: Brush, end: i32) -> (i32, i32) {
    let h = land.h;
    let base = d.int(164, 178);
    b.skyline(land, &[(26, 64), (66, 130), (104, base), (326, base - 4), (380, 126), (end - 50, 114), (end - 14, 96), (end, 60)], true, d);
    let y = h - base;
    let (c, tall) = (212, 168);
    land.rect(b.left(116, 200), y - 60, 200, 60, 0);
    land.rect(b.left(116, 200), y, 200, 12, GROUND);
    let half = |k: i32| 58 - 22 * k / tall;
    for k in 0..tall {
        let w = half(k);
        land.rect(b.x(c) - w, y - 1 - k, 2 * w + 1, 1, METAL);
        land.rect(b.x(c) - w + 5, y - 1 - k, 2 * w - 9, 1, PANE);
        // os furos de ralar
        if k % 14 < 4 && k > 24 {
            for i in -3..=3 {
                land.rect(b.x(c + i * 13 + 6 * (k / 14 % 2)) - 2, y - 1 - k, 5, 1, DARK);
            }
        }
    }
    // (os furos são só o desenho do fundo: por dentro é oco)
    for k in 0..tall {
        let w = half(k) - 5;
        for x in b.x(c) - w..=b.x(c) + w {
            if land.mat(x, y - 1 - k) == DARK {
                land.set(x, y - 1 - k, BACK);
            }
        }
    }
    for side in [-1, 1] {
        // as portas de baixo e a janela do alto
        land.rect(b.x(c + side * 56) - 7, y - 18, 15, 18, PANE);
        land.rect(b.x(c + side * 40) - 7, y - tall + 26, 15, 18, PANE);
    }
    let mut side = 1;
    for k in 1..=6 {
        let w = half(k * 22);
        land.rect(b.x(c + side * (w - 20)) - 16, y - k * 22, 33, 3, METAL);
        side = -side;
    }
    // a alça e a saída de cima
    land.rect(b.x(c) - 12, y - tall, 25, 14, PANE);
    for dx in [-24, 21] {
        land.rect(b.x(c) + dx, y - tall - 26, 4, 26, RED);
    }
    land.rect(b.x(c) - 24, y - tall - 30, 49, 5, RED);
    b.burrow(land, &[(46, h - 104, 15), (120, h - 96, 26), (c, h - 92, 34), (300, h - 96, 24), (end - 60, h - 98, 15), (end - 16, h - 102, 15)]);
    b.burrow(land, &[(130, h - 106, 14), (84, h - 142, 14), (60, h - 146, 15)]);
    b.burrow(land, &[(300, h - 104, 14), (352, h - 140, 15)]);
    pores(land, d, b, (40, end - 20), 22);
    (c + 20, y - tall - 32)
}

/// A faca largada de uma beira à outra: a lâmina é a ponte.
fn knife(land: &mut Land, b: Brush, mid: i32, half: i32) {
    let y = land.h - 98;
    for dx in -half - 30..=half + 44 {
        let x = b.x(mid + dx);
        if dx > half + 4 {
            land.fill_air(x, y - 2, 1, 8, if (dx - half) % 14 < 3 { METAL } else { WOOD });
        } else {
            // a ponta afina
            let tall = ((dx + half + 30) / 5).min(8);
            land.fill_air(x, y, 1, tall, if tall > 5 { METAL } else { PAPER });
        }
    }
}

/// O espeto que liga os dois altos: palito, azeitonas e tomatinhos.
fn skewer(land: &mut Land, b: Brush, a: (i32, i32), z: (i32, i32)) {
    let n = z.0 - a.0;
    let y = |i: i32| a.1 + (z.1 - a.1) * i / n + 34 * i * (n - i) / (n * n);
    for i in 0..=n {
        land.fill_air(b.x(a.0 + i), y(i), 1, 3, WOOD);
    }
    for k in 1..8 {
        let i = n * k / 8;
        let (x, y) = (b.x(a.0 + i), y(i) + 3);
        let clear = (-12..14).step_by(4).all(|dy| [-12, 0, 12].iter().all(|dx| matches!(land.mat(x + dx, y + dy), 0 | WOOD)));
        if clear {
            land.oval(x, y, 11, 7, if k % 2 == 0 { RED } else { LEAF });
            land.rect(x + 7, y - 2, 3, 4, if k % 2 == 0 { LEAF } else { RED });
        }
    }
}
