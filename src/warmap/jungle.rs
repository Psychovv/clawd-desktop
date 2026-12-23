//! A Selva Perdida: a pirâmide do ídolo de ouro, a árvore gigante oca com as casinhas e o planalto do avião
//! caído. Por baixo dos três, as grutas da cobra.

use super::mass::{rough, Brush};
use super::pen::{curve, even, Pen};
use super::{Dice, Land, Rail, Spot, BACK, BARK, CANOPY, DARK, DESK, FALLS, FOLIAGE, GOLD, GROUND, HOLLOW, ICE, LAMP, METAL, PANE, PAPER, PLANKS, RED, RUIN, STEEL, STONE, TEMPLE, VINE, WOOD};

/// Os rios entre uma terra e outra.
const RIVERS: [(i32, i32); 2] = [(707, 785), (1256, 1340)];
/// Os andares da pirâmide.
const TIERS: i32 = 9;
const TIER: i32 = 36;
/// O meio da pirâmide e o da árvore.
const TEMPLE_X: i32 = 340;
const TREE_X: i32 = 1020;
/// A cobra: a altura dela do chão e quantos pixels anda por segundo.
const BELLY: i32 = 13;
const SLITHER: f32 = 330.0;

pub fn build(land: &mut Land, d: &mut Dice) {
    let rough = rough(land, d);
    let b = Brush::new(land, &rough, d.rng.chance(0.5));
    let h = land.h;
    let base = h - d.int(118, 134);
    let root = h - d.int(118, 142);
    b.skyline(land, &[(14, 56), (56, h - base), (640, h - base), (670, 104), (RIVERS[0].0, 44)], true, d);
    b.skyline(land, &[(RIVERS[0].1, 44), (826, h - root - 6), (922, h - root + 12), (1118, h - root + 12), (1214, h - root - 4), (RIVERS[1].0, 44)], true, d);
    let (left, right) = (d.int(326, 354), d.int(366, 394));
    let dip = d.int(284, 300);
    let hills = [(RIVERS[1].1, 60), (1362, 240), (1398, left - 14), (1456, left), (1520, dip + 24), (1564, dip), (1668, dip + 22), (1742, right), (1816, right - 10), (1856, 230), (1888, 60)];
    b.skyline(land, &hills, true, d);
    let mut p = Pen { land, b };
    p.flat(64, 612, base);
    let upper = d.rng.chance(0.65);
    grottos(&mut p, d);
    plateau(&mut p, d, h - dip);
    temple(&mut p, base);
    tree(&mut p, d, root);
    bridges(&mut p, base);
    furnish(&mut p, d, base);
    p.land.rail = lair(&p, upper);
    p.spot(Spot::Portal, TEMPLE_X, h - 86);
    p.spot(Spot::Portal, 1770, 262);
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
    p.burrow(&[(18, 564, 15), (100, y(546), 19), (210, y(540), 21), (340, y(538), 27), (480, y(540), 21), (610, y(546), 19), (RIVERS[0].0, 564, 15)]);
    p.burrow(&[(RIVERS[0].1, 564, 15), (850, y(544), 20), (935, y(532), 23), (TREE_X, y(534), 31), (1105, y(532), 23), (1190, y(544), 20), (RIVERS[1].0, 564, 15)]);
    // o planalto tem dois andares, ligados por dois poços
    let up = [(1348, 392, 19), (1401, y(374), 20), (1459, y(362), 25), (1539, y(372), 30), (1628, y(364), 27), (1704, y(338), 22), (1773, y(322), 26), (1867, 370, 18)];
    p.burrow(&up);
    p.burrow(&[(RIVERS[1].1, 556, 16), (1414, y(532), 20), (1511, y(526), 26), (1608, y(518), 32), (1704, y(522), 27), (1801, y(530), 20), (1890, 556, 16)]);
    p.burrow(&[(1554, 392, 14), (1532, 440, 13), (1514, 506, 14)]);
    p.burrow(&[(1728, 340, 14), (1756, 410, 13), (1726, 502, 14)]);
    // a claraboia, ao lado do avião
    p.burrow(&[(1700, 340, 14), (1692, 300, 13), (1688, 258, 14)]);
}

/// Cristais na gruta, a nascente e a cachoeira, e o avião.
fn plateau(p: &mut Pen, d: &mut Dice, dip: i32) {
    for (x, tall) in [(1566, 15), (1580, 24), (1595, 13), (1664, 19), (1678, 11), (1788, 14)] {
        if let Some(y) = p.floor(x, 486) {
            p.peak(x, y - tall, 5, tall + 2, ICE);
        }
    }
    for (x, tall) in [(1590, 14), (1606, 20), (1800, 12)] {
        if let Some(y) = p.floor(x, 330) {
            p.peak(x, y - tall, 5, tall + 2, ICE);
        }
    }
    // (e os que descem do teto)
    for (x, from, tall) in [(1602, 522, 20), (1622, 522, 13), (1500, 368, 15), (1780, 322, 13)] {
        let roof = (0..80).map(|k| from - k).find(|&y| p.land.at(p.b.x(x), y));
        for k in 0..roof.map_or(0, |_| tall) {
            let half = 4 - 4 * k / tall;
            p.rect(x - half, roof.unwrap_or(0) + k, 2 * half + 1, 1, ICE);
        }
    }
    // a água sai da gruta de cima e despenca no rio
    let mouth = p.floor(1360, 366).unwrap_or(406);
    for x in 1328..1354 {
        let from = mouth - 2 + (1354 - x) * (1354 - x) / 60;
        p.back(x, from, 1, p.land.h - from, FALLS);
    }
    for x in 1348..1404 {
        if let Some(y) = p.floor(x, 366).filter(|y| *y < 446) {
            p.land.back_only(p.b.x(x), y - 3, 1, 3, FALLS);
            p.back(x, y - 3, 1, 3, FALLS);
        }
    }
    plane(p, d.int(1576, 1588), dip);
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
const TORCHES: [(i32, i32); 9] = [(-250, 30), (-158, 34), (-66, 34), (20, 34), (92, 34), (250, 30), (-142, 146), (0, 146), (84, 146)];
const FACES: [(i32, i32); 5] = [(-206, 30), (-26, 34), (60, 34), (-34, 146), (46, 146)];
/// Onde fica o pé do ídolo, na mesma conta.
const ALTAR: (i32, i32) = (-112, 121);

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
    let half = |k: i32| 246 - k * 24;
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
    room(p, c - 180, 44, 358, 40);
    room(p, c - 280, 36, 110, 32);
    room(p, c + 168, 36, 112, 32);
    room(p, c - 154, 160, 300, 54);
    for (x, w) in [(c - 144, 16), (c - 86, 70), (c + 24, 56)] {
        // teto em degraus
        room(p, x, 166, w, 8);
    }
    room(p, c - 64, 262, 130, 54);
    // poços: do santuário ao tesouro, dele ao ídolo, do ídolo ao porão e do porão à gruta
    room(p, c - 11, 324, 24, 66);
    room(p, c - 86, 214, 30, 60);
    room(p, c - 86, 246, 32, 38);
    room(p, c + 112, 108, 30, 70);
    let deep = (base + 10..base + 90).find(|&y| p.land.mat(p.b.x(c - 193), y) == BACK).unwrap_or(base + 60);
    room(p, c - 206, 8, 26, deep - base + 12);
    for (x, y) in [(c - 11, 304), (c + 1, 282),] {
        p.rect(x, up(y), 13, 3, STONE);
    }
    rungs(p, c - 206, 26, base + 14);
    rungs(p, c + 112, 30, up(88));
    rungs(p, c - 86, 30, up(196));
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
    p.land.spots.push((Spot::Hatch, p.b.x(c + 127), up(186) + 30));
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
    let top = 122;
    // galhos primeiro, para o tronco nascer por cima deles
    let mut lean = || d.int(-7, 7);
    let limbs = [
        [(c - 30, 276, 15), (c - 109, 254 + lean(), 11), (c - 210, 201, 6)],
        [(c + 30, 254, 15), (c + 118, 225 + lean(), 11), (c + 237, 170, 6)],
        [(c - 30, 190, 15), (c - 92, 154 + lean(), 12), (c - 168, 107, 7)],
        [(c + 30, 174, 15), (c + 84, 138 + lean(), 12), (c + 160, 96, 7)],
        [(c - 34, 361, 12), (c - 101, 345 + lean(), 9), (c - 180, 323, 5)],
        [(c + 34, 355, 12), (c + 109, 331 + lean(), 9), (c + 198, 304, 5)],
    ];
    for dots in &limbs {
        stroke(p, dots, 2.0, BARK);
    }
    let low = root + 12;
    for y in top..low {
        let k = (y - top) as f32 / (low - top) as f32;
        let k6 = k * k * k * k * k * k;
        let up = (1.0 - k) * (1.0 - k) * (1.0 - k) * (1.0 - k);
        let half = 60 + (k6 * 80.0) as i32 + (up * 30.0) as i32;
        let half = half + (3.0 * p.b.grain(c + 90, y)) as i32;
        p.rect(c - half, y, 2 * half, 1, BARK);
    }
    // raízes
    for (dx, r) in [(-126, 8), (-88, 11), (88, 11), (126, 8)] {
        stroke(p, &[(c + dx * 5 / 8, low - 40, r + 2), (c + dx * 7 / 8, low - 14, r), (c + dx + dx.signum() * 28, low + 6, 5)], 2.0, BARK);
    }
    // a copa: um monte de tufos
    let puffs = [(-235, 167, 36), (-190, 102, 44), (-126, 77, 46), (-59, 61, 48), (17, 56, 49), (92, 64, 48), (165, 83, 44), (245, 144, 37), (-186, 314, 22), (207, 293, 24)];
    for (dx, y, r) in puffs {
        let (x, y) = (c + dx + d.int(-6, 6), y + d.int(-5, 5));
        stroke(p, &[(x - r * 2 / 3, y + r / 5, r * 2 / 3), (x, y - r / 6, r * 4 / 5), (x + r * 2 / 3, y + r / 5, r * 2 / 3)], 7.0, CANOPY);
    }
    stroke(p, &[(c - 173, 102, 18), (c - 76, 105, 25), (c + 76, 105, 25), (c + 173, 102, 18)], 7.0, CANOPY);
    // dentro dela, um caminho de folhas
    within(p, &[(c - 198, 103, 15), (c - 126, 84, 18), (c - 42, 78, 19), (c + 50, 78, 19), (c + 126, 84, 18), (c + 171, 92, 15)], 5.0, CANOPY, FOLIAGE);
    p.rect(c - 34, 78, 26, 56, FOLIAGE);
    p.rect(c - 134, 97, 268, 4, CANOPY);
    p.rect(c - 34, 97, 26, 4, FOLIAGE);
    // o oco, com um degrau de cada lado
    for y in 132..low - 26 {
        let half = if y > low - 90 { 46 } else { 34 };
        for x in c - half..c + half {
            let x = p.b.x(x);
            if matches!(p.land.mat(x, y), BARK | CANOPY) {
                p.land.set(x, y, HOLLOW);
            }
        }
    }
    for (k, up) in (20..low - 101).step_by(20).enumerate() {
        let y = low - up;
        let (left, narrow) = (k % 2 == 0, y < 152);
        // os últimos cabem no buraco que dá na copa
        let (x, w) = if narrow { (if left { -34 } else { -20 }, 12) } else { (if left { -34 } else { 8 }, 26) };
        p.rect(c + x, y, w, 4, WOOD);
        if k % 3 == 1 && !narrow {
            p.back(c - 1, y - 6, 2, 5, STEEL);
            p.rect(c - 2, y - 1, 4, 4, LAMP);
        }
    }
    // varandas
    for (x, y) in [(-112, 320), (34, 233), (34, 329), (-112, 228), (-94, 144), (28, 132)] {
        let x = c + x;
        hollow(p, x, y, 80, 28, HOLLOW);
        p.rect(x, y + 28, 80, 4, WOOD);
    }
    // o salão das raízes, de fora a fora, e o buraco que desce para a gruta
    hollow(p, c - 170, low - 34, 340, 34, HOLLOW);
    p.rect(c - 160, low, 320, 5, BARK);
    p.rect(c - 14, low - 4, 30, 66, HOLLOW);
    rungs(p, c - 14, 30, low + 16);
    for x in [-86, 84] {
        p.rect(c + x, low - 34, 3, 6, STEEL);
        p.rect(c + x - 1, low - 28, 5, 4, LAMP);
    }
    // as casinhas
    for (dx, y) in [(-166, 214), (122, 194), (-150, 322), (98, 312)] {
        house(p, c + dx, y);
    }
    // cipós da copa
    for i in 0..15 {
        let x = c - 252 + i * 36 + d.int(-14, 14);
        let from = (50..240).rev().find(|&y| p.land.mat(p.b.x(x), y) == CANOPY);
        let long = d.int(28, 96);
        let Some(y) = from.filter(|_| (x - c).abs() > 96) else { continue };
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
        (Some((c + 48, base - TIER * TIERS + 1)), end(p, TREE_X - 252, 114)),
        (end(p, TREE_X + 264, 90), end(p, 1408, 150)),
        (end(p, 643, 380), end(p, 820, 380)),
        (end(p, 1220, 380), Some((1360, 414))),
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
    let x = TEMPLE_X + 297;
    let y = base;
    p.rect(x - 36, y, 62, 16, GROUND);
    p.rect(x + 26, y + 7, 12, 14, GROUND);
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
    for (x, lean) in [(40, -8), (846, -10), (1198, 10), (1436, -8), (1762, 6)] {
        let x = x + d.int(-8, 8);
        if let Some(y) = p.floor(x, 130).filter(|&y| p.land.mat(p.b.x(x), y + 4) == GROUND) {
            palm(p, x, y, d.int(30, 42), lean);
        }
    }
    for _ in 0..36 {
        let x = d.int(30, p.land.w - 30);
        let Some(y) = p.floor(x, [130, 330, 512][d.int(0, 2) as usize]) else { continue };
        if p.land.mat(p.b.x(x), y) == GROUND {
            fern(p, x, y, d.int(4, 9));
        }
    }
    for (x, from) in [(836, 380), (1204, 380), (1470, 150), (1806, 110), (1640, 490), (TREE_X - 50, 16)] {
        p.spot(Spot::Spring, x, from);
    }
    // onde a cobra cospe quem engoliu
    for (x, from) in [(1212, 380), (617, 380), (56, 380)] {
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
    let mut knots = vec![(p.land.w + 52, h + 70), (p.land.w + 30, h - 20)];
    if upper {
        knots.extend([(1908, 446), (1867, 372), (1773, 332), (1704, 346), (1628, 374), (1539, 384), (1459, 372), (1401, 380), (1348, 386), (1312, 424), (1284, 520)]);
    } else {
        knots.extend([(1890, 558), (1801, 536), (1704, 532), (1608, 534), (1511, 534), (1414, 536), (1340, 554), (1298, 520)]);
    }
    knots.extend([(1256, 564), (1190, 548), (1105, 538), (TREE_X, 544), (935, 538), (850, 548), (785, 560), (746, 520), (707, 560), (610, 550), (480, 544), (340, 548), (210, 544), (100, 550), (18, 562), (-30, h - 20), (-70, h + 90)]);
    let line = even(&curve(&knots));
    // dentro da gruta ela vai rente ao chão
    let low: Vec<f32> = line
        .iter()
        .map(|&(x, y)| {
            let (xi, yi) = (x as i32, y as i32);
            let cave = (4..p.land.w - 4).contains(&xi) && matches!(p.land.mat(p.b.x(xi), yi), BACK | HOLLOW | RUIN | FALLS | ICE | FOLIAGE);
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
