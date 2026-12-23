//! A Selva Perdida: a pirâmide do ídolo de ouro, a árvore gigante oca com as casinhas e o planalto do avião
//! caído. Por baixo dos três, as grutas da cobra.

use super::mass::{rough, Brush};
use super::pen::{curve, even, Pen};
use super::{Dice, Land, Rail, Spot, BACK, BARK, CANOPY, DARK, DESK, FALLS, FOLIAGE, GOLD, GROUND, HOLLOW, ICE, LAMP, METAL, PANE, PAPER, PLANKS, RED, RUIN, STEEL, STONE, TEMPLE, VINE, WOOD};

/// Os rios entre uma terra e outra.
const RIVERS: [(i32, i32); 2] = [(846, 934), (1498, 1592)];
/// Os andares da pirâmide.
const TIERS: i32 = 9;
const TIER: i32 = 36;
/// O meio da pirâmide e o da árvore.
const TEMPLE_X: i32 = 425;
const TREE_X: i32 = 1212;
/// A cobra: a altura dela do chão e quantos pixels anda por segundo.
const BELLY: i32 = 13;
const SLITHER: f32 = 330.0;

pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let h = land.h;
    let base = h - d.int(118, 134);
    let root = h - d.int(118, 142);
    b.skyline(land, &[(16, 56), (74, h - base), (770, h - base), (806, 104), (RIVERS[0].0, 44)], true, d);
    b.skyline(land, &[(RIVERS[0].1, 44), (984, h - root - 6), (1100, h - root + 12), (1320, h - root + 12), (1444, h - root - 4), (RIVERS[1].0, 44)], true, d);
    let (left, right) = (d.int(366, 402), d.int(420, 456));
    let dip = d.int(292, 312);
    let hills = [(RIVERS[1].1, 60), (1628, 262), (1682, left - 14), (1776, left), (1862, dip + 30), (1930, dip), (2050, dip + 26), (2160, right), (2284, right - 10), (2342, 250), (2388, 60)];
    b.skyline(land, &hills, true, d);
    let mut p = Pen { land, b };
    p.flat(104, 746, base);
    let upper = d.rng.chance(0.65);
    grottos(&mut p, d);
    plateau(&mut p, d, h - dip);
    temple(&mut p, base);
    tree(&mut p, d, root);
    bridges(&mut p, base);
    furnish(&mut p, d, base);
    p.land.rail = lair(&p, upper);
    p.spot(Spot::Portal, 424, h - 86);
    p.spot(Spot::Portal, 2216, 330);
}

/// Traço grosso de qualquer material, com a beirada irregular.
fn stroke(p: &mut Pen, dots: &[(i32, i32, i32)], amp: f32, m: u8) {
    let b = p.b;
    b.sweep(dots, amp, |x, y| p.land.set(x, y, m));
}

/// O mesmo, só onde já é `old`.
fn within(p: &mut Pen, dots: &[(i32, i32, i32)], amp: f32, old: u8, new: u8) {
    let b = p.b;
    b.sweep(dots, amp, |x, y| {
        if p.land.mat(x, y) == old {
            p.land.set(x, y, new);
        }
    });
}

/// Escava uma sala no que já é sólido.
fn hollow(p: &mut Pen, x: i32, y: i32, w: i32, tall: i32, m: u8) {
    for (x, y) in (x..x + w).flat_map(|x| (y..y + tall).map(move |y| (x, y))) {
        let x = p.b.x(x);
        if p.land.at(x, y) || p.land.mat(x, y) == BACK {
            p.land.set(x, y, m);
        }
    }
}

/// Degraus de tábua presos numa corda, de `top` até o chão da gruta, num poço que vai de `x` a `x + w`.
fn rungs(p: &mut Pen, x: i32, w: i32, top: i32) {
    let Some(floor) = (top + 6..p.land.h).find(|&y| p.land.at(p.b.x(x + w / 2), y)) else { return };
    for (k, y) in (top..floor - 14).step_by(18).enumerate() {
        let at = if k % 2 == 0 { x } else { x + w - 13 };
        p.rect(at, y, 13, 3, WOOD);
        p.back(at + 6, y + 3, 1, 15.min(floor - y - 3), VINE);
        for k in 0..15.min(floor - y - 3) {
            p.land.back_only(p.b.x(at + 6), y + 3 + k, 1, 1, VINE);
        }
    }
}

fn grottos(p: &mut Pen, d: &mut Dice) {
    let mut y = |a: i32| a + d.int(-6, 6);
    // debaixo da pirâmide e das raízes
    p.burrow(&[(18, 684, 15), (120, y(666), 19), (260, y(660), 21), (424, y(658), 27), (600, y(660), 21), (740, y(666), 19), (RIVERS[0].0, 684, 15)]);
    p.burrow(&[(RIVERS[0].1, 684, 15), (1010, y(664), 20), (1110, y(652), 23), (TREE_X, y(654), 31), (1320, y(652), 23), (1420, y(664), 20), (RIVERS[1].0, 684, 15)]);
    // o planalto tem dois andares, ligados por dois poços
    let up = [(1604, 508, 19), (1680, y(486), 20), (1764, y(470), 26), (1880, y(486), 34), (2010, y(476), 29), (2120, y(448), 22), (2220, y(430), 27), (2356, 486, 18)];
    p.burrow(&up);
    p.burrow(&[(RIVERS[1].1, 676, 16), (1700, y(652), 20), (1840, y(644), 28), (1980, y(634), 35), (2120, y(640), 28), (2260, y(650), 20), (2390, 676, 16)]);
    p.burrow(&[(1902, 510, 14), (1874, 560, 13), (1852, 624, 14)]);
    p.burrow(&[(2150, 450, 14), (2184, 520, 13), (2146, 616, 14)]);
    // a claraboia, ao lado do avião
    p.burrow(&[(2082, 452, 14), (2070, 414, 13), (2064, 372, 14)]);
}

/// Cristais na gruta, a nascente e a cachoeira, e o avião.
fn plateau(p: &mut Pen, d: &mut Dice, dip: i32) {
    for (x, tall) in [(1916, 15), (1930, 24), (1945, 13), (2056, 19), (2070, 11), (2236, 14)] {
        if let Some(y) = p.floor(x, 600) {
            p.peak(x, y - tall, 5, tall + 2, ICE);
        }
    }
    for (x, tall) in [(1888, 14), (1904, 20), (2250, 12)] {
        if let Some(y) = p.floor(x, 440) {
            p.peak(x, y - tall, 5, tall + 2, ICE);
        }
    }
    // (e os que descem do teto)
    for (x, from, tall) in [(1968, 640, 20), (1990, 640, 13), (1850, 480, 15), (2190, 430, 13)] {
        let roof = (0..80).map(|k| from - k).find(|&y| p.land.at(p.b.x(x), y));
        for k in 0..roof.map_or(0, |_| tall) {
            let half = 4 - 4 * k / tall;
            p.rect(x - half, roof.unwrap_or(0) + k, 2 * half + 1, 1, ICE);
        }
    }
    // a água sai da gruta de cima e despenca no rio
    let mouth = p.floor(1614, 480).unwrap_or(520);
    for x in 1580..1606 {
        let from = mouth - 2 + (1606 - x) * (1606 - x) / 60;
        p.back(x, from, 1, p.land.h - from, FALLS);
    }
    for x in 1600..1680 {
        if let Some(y) = p.floor(x, 480).filter(|y| *y < 560) {
            p.land.back_only(p.b.x(x), y - 3, 1, 3, FALLS);
            p.back(x, y - 3, 1, 3, FALLS);
        }
    }
    plane(p, d.int(1948, 1964), dip);
}

/// O avião enfiado de bico no morro: dá para entrar pela fuselagem rasgada.
fn plane(p: &mut Pen, x: i32, dip: i32) {
    let y = dip - 22;
    // terra revirada na ponta
    stroke(p, &[(x - 98, y + 34, 16), (x - 72, y + 36, 13)], 4.0, GROUND);
    let hull = [(x - 84, y + 14, 12), (x - 60, y + 8, 17), (x, y - 6, 18), (x + 46, y - 18, 15), (x + 74, y - 25, 8)];
    stroke(p, &hull, 0.0, PAPER);
    let belly = [(x - 62, y + 14, 12), (x, y, 14), (x + 46, y - 13, 11)];
    stroke(p, &belly, 0.0, PLANKS);
    // a faixa vermelha, as janelas e a cabine
    for i in -80..=74 {
        let top = y - 6 - i * 23 / 100;
        if p.land.mat(p.b.x(x + i), top - 13) == PAPER {
            p.rect(x + i, top - 13, 1, 3, RED);
        }
    }
    for k in 0..5 {
        p.oval(x - 40 + k * 20, y - k * 5 + 4, 4, 4, PANE);
        p.oval(x - 41 + k * 20, y - k * 5 + 3, 2, 2, STEEL);
    }
    stroke(p, &[(x - 78, y + 5, 5), (x - 72, y + 3, 6)], 0.0, PANE);
    // o rasgo no teto
    p.rect(x - 22, y - 26, 26, 22, 0);
    p.back(x - 22, y - 12, 26, 8, PLANKS);
    // leme, asa quebrada e hélice torta
    for i in 0..34 {
        p.rect(x + 54 + i * 2 / 3, y - 24 - i, 20 - i / 3, 1, if i % 12 < 9 { RED } else { PAPER });
    }
    p.thin((x - 8, y + 12), (x + 34, y + 34), 5, METAL);
    p.rect(x - 98, y + 4, 4, 22, STEEL);
    p.rect(x - 100, y + 10, 8, 9, DARK);
    for k in 0..3 {
        // remendos
        p.rect(x - 52 + k * 34, y + 22 - k * 8, 6, 3, METAL);
    }
}

/// As tochas e as caras entalhadas, contando do meio da pirâmide e do chão.
const TORCHES: [(i32, i32); 9] = [(-300, 30), (-196, 34), (-80, 34), (24, 34), (130, 34), (300, 30), (-160, 146), (0, 146), (100, 146)];
const FACES: [(i32, i32); 5] = [(-250, 30), (-30, 34), (76, 34), (-84, 146), (52, 146)];
/// Onde fica o pé do ídolo, na mesma conta.
const ALTAR: (i32, i32) = (-130, 121);

/// Quanto cada tocha e cada cara estão longe do ídolo (com a pedra rolando para a direita).
pub fn torches() -> [(i32, i32); 9] {
    TORCHES.map(|(x, y)| (x - ALTAR.0, ALTAR.1 - y - 2))
}

pub fn faces() -> [(i32, i32); 5] {
    FACES.map(|(x, y)| (x - ALTAR.0, ALTAR.1 - y + 4))
}

/// A pirâmide: por fora se sobe pelos degraus; por dentro, do porão ao santuário.
fn temple(p: &mut Pen, base: i32) {
    let c = TEMPLE_X;
    let half = |k: i32| 300 - k * 31;
    for k in 0..TIERS {
        let y = base - TIER * (k + 1);
        p.rect(c - half(k), y, 2 * half(k), TIER + 1, TEMPLE);
        p.rect(c - half(k), y, 2 * half(k), 4, STONE);
        for s in 0..12 {
            // (degrau baixinho: sobe-se andando)
            let (w, sy) = (27 - s * 27 / 12, base - TIER * k - 3 * (s + 1));
            p.rect(c - half(k) - w, sy, w, 3, TEMPLE);
            p.rect(c + half(k), sy, w, 3, TEMPLE);
        }
        // mato nos degraus e cipó escorrendo
        for (i, x) in [c - half(k) + 3, c + half(k) - 13].into_iter().enumerate() {
            if (k * 7 + i as i32 * 5) % 3 != 0 {
                p.rect(x, y + 3, 10, 2, CANOPY);
                for j in 0..3 {
                    p.rect(x + j * 4, y + 5, 1, 4 + (j * 5 + k * 3) % 9, CANOPY);
                }
            }
        }
    }
    let up = |y: i32| base - y;
    // o santuário lá em cima
    let top = up(TIER * TIERS);
    p.rect(c - 43, top - 44, 86, 44, 0);
    p.back(c - 43, top - 44, 86, 44, RUIN);
    for x in [-40, -18, 11, 33] {
        p.rect(c + x, top - 44, 7, 44, PLANKS);
        p.rect(c + x + 1, top - 44, 5, 44, STEEL);
    }
    p.rect(c - 53, top - 52, 106, 9, STONE);
    p.rect(c - 37, top - 62, 74, 10, TEMPLE);
    p.peak(c, top - 92, 26, 30, GOLD);
    // o porão, de porta a porta; a sala do ídolo; e a do tesouro
    let room = |p: &mut Pen, x: i32, y: i32, w: i32, tall: i32| hollow(p, x, up(y), w, tall, RUIN);
    room(p, c - 224, 44, 446, 40);
    room(p, c - 330, 36, 120, 32);
    room(p, c + 210, 36, 122, 32);
    room(p, c - 190, 160, 372, 54);
    for (x, w) in [(c - 176, 30), (c - 104, 84), (c + 30, 70)] {
        // teto em degraus
        room(p, x, 166, w, 8);
    }
    room(p, c - 64, 262, 130, 54);
    // poços: do santuário ao tesouro, dele ao ídolo, do ídolo ao porão e do porão à gruta
    room(p, c - 11, 324, 24, 66);
    room(p, c - 93, 214, 30, 60);
    room(p, c - 93, 246, 32, 38);
    room(p, c + 140, 108, 30, 70);
    let deep = (base + 10..base + 90).find(|&y| p.land.mat(p.b.x(c - 247), y) == BACK).unwrap_or(base + 60);
    room(p, c - 260, 8, 26, deep - base + 12);
    for (x, y) in [(c - 11, 304), (c + 1, 282),] {
        p.rect(x, up(y), 13, 3, STONE);
    }
    rungs(p, c - 260, 26, base + 14);
    rungs(p, c + 140, 30, up(88));
    rungs(p, c - 93, 30, up(196));
    // um monte de moedas
    for x in -44..=44 {
        let tall = 13 - x * x / 140;
        p.rect(c + x, up(208) - tall, 1, tall, GOLD);
    }
    for x in [-58, 54] {
        p.rect(c + x, up(258), 6, 50, STEEL);
    }
    // o altar, e o alçapão da pedra em cima dele
    let altar = c + ALTAR.0;
    let floor = up(ALTAR.1 - 15);
    p.rect(altar - 17, floor - 5, 34, 5, STONE);
    p.rect(altar - 11, floor - 13, 22, 8, TEMPLE);
    p.rect(altar - 13, floor - 15, 26, 3, STONE);
    p.rect(altar - 16, up(186), 32, 28, RUIN);
    p.land.spots.push((Spot::Idol, p.b.x(altar), floor - 15));
    p.land.spots.push((Spot::Hatch, p.b.x(c + 155), up(186) + 30));
    // tochas e caras entalhadas
    for (x, y) in TORCHES {
        p.rect(c + x, up(y), 2, 6, WOOD);
        p.land.rect(p.b.left(c + x, 2), up(y) - 4, 2, 4, LAMP);
    }
    for (x, y) in FACES {
        let x = c + x;
        p.rect(x - 7, up(y), 15, 13, HOLLOW);
        p.rect(x - 5, up(y) + 3, 4, 3, PANE);
        p.rect(x + 2, up(y) + 3, 4, 3, PANE);
        p.rect(x - 3, up(y) + 9, 7, 2, PANE);
    }
}

/// A árvore gigante, oca de cima a baixo.
fn tree(p: &mut Pen, d: &mut Dice, root: i32) {
    let c = TREE_X;
    let top = 150;
    // galhos primeiro, para o tronco nascer por cima deles
    let mut lean = || d.int(-10, 10);
    let limbs = [
        [(c - 30, 344, 16), (c - 130, 316 + lean(), 12), (c - 250, 250, 6)],
        [(c + 30, 316, 16), (c + 140, 280 + lean(), 12), (c + 282, 210, 6)],
        [(c - 30, 236, 16), (c - 110, 190 + lean(), 13), (c - 200, 130, 8)],
        [(c + 30, 216, 16), (c + 100, 170 + lean(), 13), (c + 190, 116, 8)],
        [(c - 34, 452, 13), (c - 120, 432 + lean(), 10), (c - 214, 404, 5)],
        [(c + 34, 444, 13), (c + 130, 414 + lean(), 10), (c + 236, 380, 5)],
    ];
    for dots in &limbs {
        stroke(p, dots, 2.0, BARK);
    }
    let low = root + 12;
    for y in top..low {
        let k = (y - top) as f32 / (low - top) as f32;
        let k6 = k * k * k * k * k * k;
        let up = (1.0 - k) * (1.0 - k) * (1.0 - k) * (1.0 - k);
        let half = 60 + (k6 * 96.0) as i32 + (up * 30.0) as i32;
        let half = half + (3.0 * p.b.grain(c + 90, y)) as i32;
        p.rect(c - half, y, 2 * half, 1, BARK);
    }
    // raízes
    for (dx, r) in [(-150, 8), (-104, 11), (104, 11), (150, 8)] {
        stroke(p, &[(c + dx * 5 / 8, low - 40, r + 2), (c + dx * 7 / 8, low - 14, r), (c + dx + dx.signum() * 34, low + 6, 5)], 2.0, BARK);
    }
    // a copa: um monte de tufos
    let puffs = [(-280, 206, 42), (-226, 124, 52), (-150, 92, 54), (-70, 72, 56), (20, 66, 58), (110, 76, 56), (196, 100, 52), (292, 178, 44), (-222, 392, 26), (246, 366, 28)];
    for (dx, y, r) in puffs {
        let (x, y) = (c + dx + d.int(-6, 6), y + d.int(-5, 5));
        stroke(p, &[(x - r * 2 / 3, y + r / 5, r * 2 / 3), (x, y - r / 6, r * 4 / 5), (x + r * 2 / 3, y + r / 5, r * 2 / 3)], 7.0, CANOPY);
    }
    stroke(p, &[(c - 206, 124, 20), (c - 90, 128, 28), (c + 90, 128, 28), (c + 206, 124, 20)], 7.0, CANOPY);
    // dentro dela, um caminho de folhas
    within(p, &[(c - 236, 126, 17), (c - 150, 104, 20), (c - 50, 96, 21), (c + 60, 96, 21), (c + 150, 104, 20), (c + 204, 112, 16)], 5.0, CANOPY, FOLIAGE);
    p.rect(c - 34, 96, 26, 66, FOLIAGE);
    p.rect(c - 160, 118, 320, 4, CANOPY);
    p.rect(c - 34, 118, 26, 4, FOLIAGE);
    // o oco, com um degrau de cada lado
    for y in 162..low - 26 {
        let half = if y > low - 90 { 46 } else { 34 };
        for x in c - half..c + half {
            let x = p.b.x(x);
            if matches!(p.land.mat(x, y), BARK | CANOPY) {
                p.land.set(x, y, HOLLOW);
            }
        }
    }
    for (k, up) in (20..low - 122).step_by(20).enumerate() {
        let y = low - up;
        let (left, narrow) = (k % 2 == 0, y < 182);
        // os últimos cabem no buraco que dá na copa
        let (x, w) = if narrow { (if left { -34 } else { -20 }, 12) } else { (if left { -34 } else { 8 }, 26) };
        p.rect(c + x, y, w, 4, WOOD);
        if k % 3 == 1 && !narrow {
            p.back(c - 1, y - 6, 2, 5, STEEL);
            p.rect(c - 2, y - 1, 4, 4, LAMP);
        }
    }
    // varandas
    for (x, y) in [(-112, 400), (34, 290), (34, 412), (-112, 284), (-94, 178), (28, 162)] {
        let x = c + x;
        hollow(p, x, y, 80, 28, HOLLOW);
        p.rect(x, y + 28, 80, 4, WOOD);
    }
    // o salão das raízes, de fora a fora, e o buraco que desce para a gruta
    hollow(p, c - 200, low - 34, 400, 34, HOLLOW);
    p.rect(c - 190, low, 380, 5, BARK);
    p.rect(c - 14, low - 4, 30, 66, HOLLOW);
    rungs(p, c - 14, 30, low + 16);
    for x in [-98, 96] {
        p.rect(c + x, low - 34, 3, 6, STEEL);
        p.rect(c + x - 1, low - 28, 5, 4, LAMP);
    }
    // as casinhas
    for (dx, y) in [(-190, 268), (150, 244), (-170, 404), (120, 392)] {
        house(p, c + dx, y);
    }
    // cipós da copa
    for i in 0..15 {
        let x = c - 300 + i * 43 + d.int(-14, 14);
        let from = (60..300).rev().find(|&y| p.land.mat(p.b.x(x), y) == CANOPY);
        let long = d.int(34, 120);
        let Some(y) = from.filter(|_| (x - c).abs() > 110) else { continue };
        p.back(x, y, 1, long, VINE);
        for k in (6..long).step_by(9) {
            p.back(x - 1 + k % 2, y + k, 2, 2, FOLIAGE);
        }
    }
}

/// Uma casinha no galho, de porta aberta dos dois lados.
fn house(p: &mut Pen, x: i32, y: i32) {
    p.rect(x - 12, y, 84, 5, WOOD);
    p.rect(x, y - 38, 60, 38, PLANKS);
    p.rect(x, y - 38, 60, 4, WOOD);
    p.rect(x, y - 36, 4, 12, WOOD);
    p.rect(x + 56, y - 36, 4, 12, WOOD);
    p.peak(x + 30, y - 58, 40, 20, DESK);
    p.window(x + 24, y - 27, 11, 11, LAMP);
    for s in [6, 50] {
        p.back(x + s, y + 5, 3, 14, WOOD);
    }
}

fn bridges(p: &mut Pen, base: i32) {
    let c = TEMPLE_X;
    let end = |p: &Pen, x: i32, from: i32| p.floor(x, from).map(|y| (x, y));
    let list = [
        (Some((c + 48, base - TIER * TIERS + 1)), end(p, TREE_X - 300, 140)),
        (end(p, TREE_X + 316, 110), end(p, 1690, 200)),
        (end(p, 782, 500), end(p, 976, 500)),
        (end(p, 1452, 500), Some((1612, 530))),
    ];
    for (a, b) in list {
        if let (Some(a), Some(b)) = (a, b) {
            p.b.beam(p.land, a, b, true);
        }
    }
    // no topo da pirâmide a ponte começa um pulo adiante: colada, ela taparia a subida
    let top = base - TIER * TIERS;
    for x in c + 53..c + 74 {
        for y in top - 14..top + 12 {
            if matches!(p.land.mat(p.b.x(x), y), WOOD | VINE) {
                p.rect(x, y, 1, 1, 0);
            }
        }
    }
}

/// Cabeças de pedra, palmeiras, samambaias e os cogumelos que jogam para o alto.
fn furnish(p: &mut Pen, d: &mut Dice, base: i32) {
    let x = 776;
    let y = base;
    p.rect(740, y, 64, 16, GROUND);
    p.rect(804, y + 7, 12, 14, GROUND);
    p.rect(x - 20, y - 46, 41, 52, STONE);
    p.rect(x - 24, y - 50, 49, 9, STONE);
    for s in [-1, 1] {
        p.rect(x + s * 11 - 4, y - 32, 9, 5, DARK);
    }
    p.rect(x - 3, y - 32, 7, 15, METAL);
    // a boca é a passagem
    p.rect(x - 24, y - 17, 49, 17, 0);
    p.back(x - 20, y - 17, 41, 17, PANE);
    for k in 0..5 {
        p.rect(x - 17 + k * 8, y - 17, 5, 3, PAPER);
    }
    p.rect(x - 24, y - 41, 6, 12, CANOPY);
    for (x, lean) in [(54, -8), (1010, -10), (1430, 10), (1742, -8), (2196, 8), (2262, 12), (1838, -6)] {
        let x = x + d.int(-8, 8);
        if let Some(y) = p.floor(x, 200).filter(|&y| p.land.mat(p.b.x(x), y + 4) == GROUND) {
            palm(p, x, y, d.int(30, 42), lean);
        }
    }
    for _ in 0..46 {
        let x = d.int(30, 2370);
        let Some(y) = p.floor(x, [180, 440, 630][d.int(0, 2) as usize]) else { continue };
        if p.land.mat(p.b.x(x), y) == GROUND {
            fern(p, x, y, d.int(4, 9));
        }
    }
    for (x, from) in [(996, 480), (1416, 480), (1720, 220), (2296, 200), (2020, 600), (TREE_X - 60, 20)] {
        p.spot(Spot::Spring, x, from);
    }
    // onde a cobra cospe quem engoliu
    for (x, from) in [(1430, 480), (756, 480), (92, 480)] {
        p.spot(Spot::Nest, x, from);
    }
}

fn palm(p: &mut Pen, x: i32, y: i32, tall: i32, lean: i32) {
    let bend = |i: i32| lean * i * i / (tall * tall);
    for i in 0..tall {
        p.back(x + bend(i), y - i, 3, 1, if i % 5 == 0 { PLANKS } else { WOOD });
    }
    let (tx, ty) = (x + lean + 1, y - tall);
    for (dx, drop) in [(-17, 7), (-14, -3), (14, -3), (17, 7), (-7, 11), (8, 11)] {
        for i in 0..=12 {
            let (fx, fy) = (tx + dx * i / 12, ty - 4 * i * (12 - i) / 36 + drop * i * i / 144);
            p.back(fx, fy, 2, 3 - i / 6, CANOPY);
        }
    }
    p.back(tx - 2, ty + 1, 2, 2, WOOD);
    p.back(tx + 2, ty + 2, 2, 2, WOOD);
}

fn fern(p: &mut Pen, x: i32, y: i32, tall: i32) {
    for (dx, up) in [(-tall, tall / 2), (-tall / 2, tall), (0, tall + 2), (tall / 2, tall), (tall, tall / 2)] {
        for i in 0..=tall {
            let (fx, fy) = (x + dx * i / tall, y - up * i * (2 * tall - i) / (tall * tall));
            p.back(fx, fy, 1, 2, FOLIAGE);
            p.land.back_only(p.b.x(fx), fy, 1, 2, FOLIAGE);
        }
    }
}

/// Por onde a cobra passa: entra pelo planalto, sai na cachoeira, atravessa as raízes e o porão da
/// pirâmide e volta para a água.
fn lair(p: &Pen, upper: bool) -> Rail {
    let h = p.land.h;
    let mut knots = vec![(2452, h + 70), (2430, h - 20)];
    if upper {
        knots.extend([(2412, 560), (2356, 488), (2220, 440), (2120, 456), (2010, 488), (1880, 500), (1764, 482), (1680, 492), (1604, 500), (1556, 540), (1522, 640)]);
    } else {
        knots.extend([(2390, 678), (2260, 656), (2120, 650), (1980, 652), (1840, 654), (1700, 656), (1592, 674), (1545, 640)]);
    }
    knots.extend([(1498, 684), (1420, 668), (1320, 658), (TREE_X, 664), (1110, 658), (1010, 668), (934, 680), (890, 640), (846, 680), (740, 670), (600, 664), (424, 668), (260, 664), (120, 670), (18, 682), (-30, h - 20), (-70, h + 90)]);
    let line = even(&curve(&knots));
    // dentro da gruta ela vai rente ao chão
    let low: Vec<f32> = line
        .iter()
        .map(|&(x, y)| {
            let (xi, yi) = (x as i32, y as i32);
            let cave = (4..2396).contains(&xi) && matches!(p.land.mat(p.b.x(xi), yi), BACK | HOLLOW | RUIN | FALLS | ICE | FOLIAGE);
            let floor = (yi..yi + 50).find(|&k| p.land.mat(p.b.x(xi), k) == GROUND).filter(|_| cave);
            floor.map_or(y, |k| (k - BELLY) as f32)
        })
        .collect();
    let dots: Vec<(i32, i32)> = (0..line.len())
        .map(|i| {
            let near = &low[i.saturating_sub(16)..(i + 17).min(low.len())];
            (p.b.x(line[i].0 as i32), (near.iter().sum::<f32>() / near.len() as f32) as i32)
        })
        .collect();
    let ms = (0..dots.len()).map(|i| (i as f32 * 2000.0 / SLITHER) as u32).collect();
    Rail { dots, ms }
}
