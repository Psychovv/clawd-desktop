//! O chefe do Chefão em Dupla na tela: ele, o que marcou no mapa, o que está jogando e a barra de vida.
//! Tudo sai do que os dois PCs já sabem (`Boss`), então quem recebe a partida vê o mesmo.

use super::omen::Pose;
use super::{ball, dot, ghost, mix, outlined, px, snake, Cam, DARK, ORANGE, OUTLINE, PANEL_EDGE, RED, WHITE, YELLOW};
use crate::behavior::{Action, CROUCH_MS};
use crate::canvas::Canvas;
use crate::life::Face;
use crate::render::TextRaster;
use crate::sprite::{self, Painter};
use crate::war::boss::{Act, LAUGH, PAW, SQUASH};
use crate::war::{Boss, Kind, Phase, War};

/// O raio da cara do palhaço, e quantas vezes a locomotiva dele é maior.
const FACE: f32 = 25.0;
const LOCO: f32 = 1.55;
/// Quantas vezes o Clawd gigante é maior que os outros.
const HUGE: f32 = 7.0;
/// A cor dele, calmo e bravo.
const HIDE: [u32; 2] = [0xffb4472f, 0xffd42a22];
const GOO: u32 = 0xff84cc16;

/// Levou pancada: pisca. Bravo: avermelha.
fn tint(war: &War, b: &Boss) -> impl Fn(u32) -> u32 + Copy {
    let flash = war.now < b.hurt_until && (war.now / 70).is_multiple_of(2);
    let hot = if b.angry() { 0.16 + 0.1 * (war.now as f32 / 160.0).sin() } else { 0.0 };
    move |color| if flash { mix(color, WHITE, 0.55) } else if hot > 0.0 { mix(color, RED, hot) } else { color }
}

/// Ele, atrás dos Clawds.
pub(super) fn draw(c: &mut Canvas, war: &War, s: i32) {
    let Some(b) = war.foe() else { return };
    let tint = tint(war, b);
    match b.kind {
        Kind::Cobra => snake::tower(c, war, b, s, tint),
        Kind::Clown => clown(c, war, b, s, tint),
        Kind::Giant => giant(c, war, b, s),
    }
    if b.angry() && b.act.is_none() {
        // bufando
        let (x, y) = b.heart();
        for i in 0..4u64 {
            let k = ((war.now + i * 330) % 1300) as f32 / 1300.0;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            dot(c, x + side * (20.0 + 14.0 * k), y - 24.0 - 22.0 * k, 5.0 * (1.0 - k) + 1.0, (((1.0 - k) * 200.0) as u32) << 24 | 0xf1e4e4, s);
        }
    }
    if b.poison > 0 {
        let (x, y) = b.heart();
        for i in 0..5u64 {
            let k = ((war.now + i * 290) % 1450) as f32 / 1450.0;
            dot(c, x + [-24.0, 17.0, -8.0, 26.0, 6.0][i as usize] + (k * 9.0).sin() * 2.0, y + 14.0 - 44.0 * k, 4.0 - 2.0 * k, (((1.0 - k * 0.6) * 255.0) as u32) << 24 | (GOO & 0xffffff), s);
        }
    }
}

fn clown(c: &mut Canvas, war: &War, b: &Boss, s: i32, tint: impl Fn(u32) -> u32 + Copy) {
    let (act, age) = b.act.map_or((None, 0), |(a, age)| (Some(a), age));
    let riding = act == Some(Act::Train) && age > 600 && b.leg.0 != b.leg.1;
    let laughing = matches!(act, Some(Act::Laugh | Act::Train));
    let beat = war.now / 90;
    let fall = if act == Some(Act::Fall) { (age as f32 / 2400.0).powi(2) } else { 0.0 };
    let shake = if riding { ((beat % 2) as f32 - 0.5) * 2.0 } else { (war.now as f32 / 420.0).sin() };
    let open = if laughing { [0.55, 1.0, 0.8, 0.35][beat as usize % 4] } else if b.angry() { 0.45 } else { 0.08 };
    let pose = Pose { r: FACE as i32, left: 0, wild: laughing || b.angry(), beat, look: b.dir as i32, blink: !laughing && war.now % 3700 < 150 };
    let (x, y) = (b.x, b.y + fall * 60.0);
    let pic = ghost::jester(FACE, b.dir, open, &pose);
    let (x0, y0) = ((x - ghost::ROOM[0] * FACE).round() as i32, (y - 62.0 - ghost::ROOM[2] * FACE + shake).round() as i32);
    for (i, p) in pic.px.iter().enumerate().filter(|(_, p)| **p != 0) {
        let (px, py) = (x0 + (i % pic.w) as i32, y0 + (i / pic.w) as i32);
        c.fill(px * s, py * s, (px + 1) * s, (py + 1) * s, tint(*p));
    }
    // o nariz: é ali que dói
    let (nx, ny) = (x + b.dir * 16.0, y - 60.0 + shake);
    let throb = 0.6 * (war.now as f32 / 230.0).sin();
    ball(c, nx, ny, 9.0 + throb, 0xff5a0c16, s);
    ball(c, nx, ny, 7.8 + throb, tint(0xffe8252f), s);
    ball(c, nx - 2.5, ny - 3.0, 1.8, 0xffffb4a8, s);
    ghost::loco(c, (x, y), b.dir, LOCO, if riding { war.now } else { 0 }, s, tint);
    if riding {
        // faísca no trilho
        for i in 0..5u64 {
            let k = ((war.now + i * 70) % 260) as f32 / 260.0;
            dot(c, x - b.dir * (14.0 + 34.0 * k), y - 1.0 - (i as f32 * 2.7) * k, 2.4 - 1.6 * k, if i % 2 == 0 { YELLOW } else { ORANGE }, s);
        }
    }
    if act == Some(Act::Laugh) && (600..1500).contains(&age) {
        // a gargalhada abrindo em volta
        let (hx, hy) = b.heart();
        for n in 0..3 {
            let r = LAUGH * ((age - 600) as f32 / 800.0) - n as f32 * 16.0;
            if (8.0..LAUGH + 4.0).contains(&r) {
                ring(c, hx, hy, r, 0.0, 2.4, [WHITE, YELLOW, ORANGE][n], s);
            }
        }
    }
}

fn giant(c: &mut Canvas, war: &War, b: &Boss, s: i32) {
    let angry = b.angry();
    let flash = war.now < b.hurt_until && (war.now / 70).is_multiple_of(2);
    let body = if flash { 0xffffe4dc } else { HIDE[usize::from(angry)] };
    let (action, t) = match b.act {
        Some((Act::Leap, age)) if age <= 400 => (Action::Land, age / 2),
        Some((Act::Leap, age)) if age < 950 => (Action::Leap, CROUCH_MS + age),
        Some((Act::Leap, age)) if age < 1500 => (Action::Fall, CROUCH_MS + age),
        Some((Act::Leap, age)) => (Action::Land, (age - 1500) / 2),
        Some((Act::Fall, age)) => (Action::Dizzy, age),
        _ if b.dizzy => (Action::Dizzy, war.now),
        _ => (Action::Idle, war.now),
    };
    let sink = matches!(b.act, Some((Act::Fall, _))).then(|| b.act.map_or(0.0, |a| (a.1 as f32 / 2400.0).powi(3) * 90.0)).unwrap_or(0.0);
    let throwing = matches!(b.act, Some((Act::Throw, _)));
    let sc = HUGE * s as f32;
    let (x, y) = (b.x, b.y + sink);
    if throwing || b.act.is_none() && b.plan == Act::Throw {
        // o braço de trás, para o alto, já com a próxima coisa na mão
        let held = b.act.is_none() || (0..b.marks.len()).any(|i| b.act.is_some_and(|(a, age)| age + 900 < b.lands(a, i)));
        arm(c, (x + b.dir * 52.0, y - 34.0), (x + b.dir * 62.0, y - 68.0), body, s);
        if held {
            chunk(c, x + b.dir * 62.0, y - 80.0, b.fallen(), 0, s);
        }
    }
    // o contorno primeiro: ele mesmo, escuro, um pixel para cada lado
    for (dx, dy, body) in [(-1.0, 0.0, OUTLINE), (1.0, 0.0, OUTLINE), (0.0, -1.0, OUTLINE), (0.0, 1.0, OUTLINE), (0.0, 0.0, body)] {
        let mut p = Painter::new(c, ((x + dx - sprite::W / 2.0 * HUGE) * s as f32).round(), ((y + dy - sprite::H * HUGE) * s as f32).round(), sc, b.dir < 0.0);
        p.body = body;
        p.face = Face::Grumpy;
        // é o chefe: de gravata
        p.tie = true;
        sprite::draw(&mut p, action, t, (0.0, 0.0));
    }
    if let Some((px, py)) = b.paw() {
        arm(c, (x + b.dir * 40.0, y - 40.0), (px, py), body, s);
        claws(c, px, py, b.dir, body, s);
        if b.act.is_some_and(|(_, age)| (700..1300).contains(&age)) {
            // o rastro
            for i in 0..7 {
                let k = i as f32;
                dot(c, px - b.dir * (26.0 + k * 9.0), py - PAW + 5.0 * k, 3.0 - k * 0.3, 0x90ffffff, s);
            }
        }
    }
}

impl Boss {
    /// Qual pedaço do escritório vem agora (só para o desenho).
    fn fallen(&self) -> usize {
        self.act.map_or(0, |(a, age)| (0..self.marks.len()).filter(|&i| age + 900 >= self.lands(a, i)).count())
    }
}

/// Um braço comprido, de um ponto a outro.
fn arm(c: &mut Canvas, a: (f32, f32), b: (f32, f32), color: u32, s: i32) {
    let n = ((a.0 - b.0).hypot(a.1 - b.1) / 4.0).max(1.0) as i32;
    for (grow, color) in [(2.0, OUTLINE), (0.0, color)] {
        for i in 0..=n {
            let k = i as f32 / n as f32;
            dot(c, a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, 13.0 + grow, color, s);
        }
    }
}

fn claws(c: &mut Canvas, x: f32, y: f32, dir: f32, color: u32, s: i32) {
    let box_ = |c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, color: u32| c.fill(px(x0.min(x1), s), px(y0, s), px(x0.max(x1), s), px(y1, s), color);
    box_(c, x - dir * 14.0, y - PAW, x + dir * 8.0, y + PAW, OUTLINE);
    box_(c, x - dir * 13.0, y - PAW + 1.0, x + dir * 7.0, y + PAW - 1.0, color);
    for k in [-1.0, 0.0, 1.0] {
        let cy = y + k * 11.0;
        for i in 0..5 {
            let i = i as f32;
            box_(c, x + dir * (7.0 + i * 2.0), cy - 3.5 + i * 0.7, x + dir * (9.0 + i * 2.0), cy + 3.5 - i * 0.7, 0xfff4ead8);
        }
    }
}

/// Um círculo tracejado, que gira.
#[allow(clippy::too_many_arguments)]
fn ring(c: &mut Canvas, x: f32, y: f32, r: f32, turn: f32, size: f32, color: u32, s: i32) {
    let n = ((r * 2.4) as i32).max(18) / 9 * 9;
    for i in (0..n).filter(|i| i % 9 < 6) {
        let a = i as f32 * std::f32::consts::TAU / n as f32 + turn;
        dot(c, x + a.cos() * r, y + a.sin() * r, size, color, s);
    }
}

/// O que ele marcou para a vez dele, por cima de tudo: dá para ver onde vai cair e sair de lá.
pub(super) fn marks(c: &mut Canvas, war: &War, s: i32) {
    let Some(b) = war.foe().filter(|b| b.act.is_none() && b.hp > 0) else { return };
    if matches!(war.phase, Phase::Over { .. }) {
        return;
    }
    // mais depressa quando é no fim desta vez
    let last = war.turn.is_multiple_of(2);
    let beat = war.now as f32 / if last { 160.0 } else { 420.0 };
    let color = if (beat as u64).is_multiple_of(2) { RED } else { ORANGE };
    let turn = war.now as f32 / 900.0;
    let (top, low) = (c.oy, c.oy + c.h as i32);
    let circle = |c: &mut Canvas, x: f32, y: f32, r: f32| {
        ring(c, x, y, r + 1.0, turn, 4.0, OUTLINE, s);
        ring(c, x, y, r, turn, 2.4, color, s);
        for (dx, dy, w, h) in [(-5.0, -0.5, 10.0, 1.0), (-0.5, -5.0, 1.0, 10.0)] {
            c.fill(px(x + dx, s), px(y + dy, s), px(x + dx + w, s), px(y + dy + h, s), color);
        }
    };
    match b.plan {
        Act::Bite | Act::Venom | Act::Balloons | Act::Throw => {
            let r = match b.plan {
                Act::Bite => 24.0,
                Act::Venom => 26.0,
                Act::Balloons => 29.0,
                _ => 39.0,
            };
            b.marks.iter().for_each(|m| circle(c, m.0, m.1, r));
        }
        Act::Dive => {
            for m in &b.marks {
                // a coluna por onde ela sobe, com o chão rachando
                for side in [-25.0, 25.0] {
                    let x = px(m.0 + side, s);
                    for i in 0..14 {
                        let y = px(m.1 - 40.0 + i as f32 * 12.0 - (war.now / 60 % 12) as f32, s);
                        c.fill(x - s, y, x + s, y + 7 * s, color);
                    }
                }
                circle(c, m.0, m.1, 16.0);
                for i in 0..3 {
                    let y = m.1 + 58.0 - ((war.now / 30 + i * 20) % 60) as f32;
                    chevron(c, m.0, y, -1.0, color, s);
                }
            }
        }
        Act::Leap => {
            for m in &b.marks {
                let (x0, x1) = (px(m.0 - SQUASH, s), px(m.0 + SQUASH, s));
                c.fill(x0, top, x1, low, 0x20ef4444);
                let step = 12 * s;
                let run = (war.now / 40) as i32 * s % step;
                for y in ((top - run).div_euclid(step) * step + run..low).step_by(step as usize) {
                    c.fill(x0 - s, y, x0 + s, y + 7 * s, color);
                    c.fill(x1 - s, y, x1 + s, y + 7 * s, color);
                }
                for i in 0..3 {
                    let y = m.1 - 150.0 + ((war.now / 14 + i * 46) % 138) as f32;
                    chevron(c, m.0, y, 1.0, color, s);
                }
            }
        }
        Act::Swipe => {
            for m in &b.marks {
                let (x0, x1) = (px(b.x.min(m.0), s), px(b.x.max(m.0), s));
                let (y0, y1) = (px(m.1 - PAW, s), px(m.1 + PAW, s));
                c.fill(x0, y0, x1, y1, 0x28ef4444);
                let step = 12 * s;
                let run = ((war.now / 30) as i32 * s % step) * b.dir as i32;
                for x in (x0.div_euclid(step) * step - step + run..x1).step_by(step as usize).filter(|x| *x >= x0) {
                    c.fill(x, y0 - s, (x + 7 * s).min(x1), y0 + s, color);
                    c.fill(x, y1 - s, (x + 7 * s).min(x1), y1 + s, color);
                }
                for i in 0..4 {
                    let x = b.x + b.dir * (60.0 + ((war.now / 12 + i * 78) % 312) as f32);
                    if x > b.x.min(m.0) + 6.0 && x < b.x.max(m.0) - 6.0 {
                        side_chevron(c, x, m.1, b.dir, color, s);
                    }
                }
            }
        }
        Act::Train => {
            let dots = &war.world.land.rail.dots;
            let (a, z) = b.leg;
            let step = (war.now / 70) as i32;
            for k in (0..(z - a).abs()).step_by(7) {
                let on = (k / 7 - step).rem_euclid(6);
                if let Some(d) = dots.get((a + k * (z - a).signum()).max(0) as usize) {
                    let (x, y) = (d.0 as f32, d.1 as f32 - 6.0);
                    dot(c, x, y, 5.0, OUTLINE, s);
                    dot(c, x, y, 3.4, if on < 2 { 0xfffff0a0 } else { color }, s);
                }
            }
            b.marks.iter().for_each(|m| circle(c, m.0, m.1 - 12.0, 22.0));
        }
        Act::Laugh => {
            let (x, y) = b.heart();
            ring(c, x, y, LAUGH + 1.0, turn * 0.4, 4.0, OUTLINE, s);
            ring(c, x, y, LAUGH, turn * 0.4, 2.4, color, s);
        }
        Act::Fall => {}
    }
}

fn chevron(c: &mut Canvas, x: f32, y: f32, way: f32, color: u32, s: i32) {
    for (size, color) in [(4.0, OUTLINE), (2.4, color)] {
        for i in -4..=4i32 {
            dot(c, x + i as f32 * 2.0, y - way * i.abs() as f32 * 1.4, size, color, s);
        }
    }
}

fn side_chevron(c: &mut Canvas, x: f32, y: f32, way: f32, color: u32, s: i32) {
    for (size, color) in [(4.0, OUTLINE), (2.4, color)] {
        for i in -4..=4i32 {
            dot(c, x - way * i.abs() as f32 * 1.4, y + i as f32 * 2.0, size, color, s);
        }
    }
}

/// O que ele jogou e ainda está no ar.
pub(super) fn flying(c: &mut Canvas, war: &War, s: i32) {
    let Some(b) = war.foe() else { return };
    let Some((act, age)) = b.act else { return };
    for i in 0..b.marks.len() {
        let Some(((x, y), t)) = b.thrown(i) else { continue };
        match act {
            Act::Venom => {
                for k in 1..5 {
                    let k = k as f32;
                    ball(c, x - b.dir * k * 3.0, y - k * 2.2 * (1.0 - 2.0 * t), 4.0 - k * 0.7, 0xb03f7d12, s);
                }
                ball(c, x, y, 6.0, 0xff25510c, s);
                ball(c, x, y, 5.0, GOO, s);
                ball(c, x - 1.5, y - 1.5, 1.2, 0xffecfccb, s);
            }
            Act::Balloons => {
                let color = [0xffd3242f, 0xff2f7dd3, 0xffe8b923, 0xff3faf5f, 0xffa44bd3, 0xffe8752c][i % 6];
                let sway = (war.now as f32 / 170.0 + i as f32).sin() * 1.5;
                (0..9).for_each(|k| dot(c, x + sway * k as f32 / 9.0, y - 5.0 - k as f32, 1.0, 0xffe5e0ee, s));
                ball(c, x + sway, y - 21.0, 8.4, OUTLINE, s);
                ball(c, x + sway, y - 21.0, 7.4, color, s);
                ball(c, x + sway - 2.5, y - 24.0, 1.6, 0xc0ffffff, s);
                ball(c, x, y, 5.0, 0xff0f0d16, s);
                ball(c, x, y, 4.0, 0xff2b2836, s);
                dot(c, x + 2.0, y - 5.0, 2.4, if (war.now / 60).is_multiple_of(2) { YELLOW } else { RED }, s);
            }
            Act::Throw => chunk(c, x, y, i, war.now / 90, s),
            _ => {}
        }
    }
    if act == Act::Dive && (500..1500).contains(&age) {
        // a terra mexendo onde ela vai sair
        if let Some(m) = b.marks.first() {
            for i in 0..9u64 {
                let k = ((war.now + i * 53) % 480) as f32 / 480.0;
                dot(c, m.0 - 24.0 + i as f32 * 6.0, m.1 + 6.0 - 20.0 * k * (1.0 - k) * 2.0, 3.6 - 2.0 * k, 0xffa98a5f, s);
            }
        }
    }
}

/// Um pedaço do escritório: um monitor, uma cadeira ou uma gaveta, girando.
fn chunk(c: &mut Canvas, x: f32, y: f32, n: usize, spin: u64, s: i32) {
    let turned = spin % 2 == 1;
    let mut r = |x0: f32, y0: f32, w: f32, h: f32, color: u32| {
        let (x0, y0, w, h) = if turned { (y0, x0, h, w) } else { (x0, y0, w, h) };
        c.fill(px(x + x0, s), px(y + y0, s), px(x + x0 + w, s), px(y + y0 + h, s), color);
    };
    match n % 3 {
        0 => {
            r(-13.0, -10.0, 26.0, 19.0, OUTLINE);
            r(-12.0, -9.0, 24.0, 17.0, 0xff3b3552);
            r(-10.0, -7.0, 20.0, 12.0, 0xff120f24);
            r(-8.0, -5.0, 11.0, 2.0, 0xff6ee7b7);
            r(-8.0, -1.0, 7.0, 2.0, 0xffb494ff);
            r(-3.0, 9.0, 6.0, 4.0, 0xff3b3552);
        }
        1 => {
            r(-9.0, -13.0, 18.0, 13.0, OUTLINE);
            r(-8.0, -12.0, 16.0, 11.0, 0xff3f7bd0);
            r(-10.0, 0.0, 20.0, 6.0, OUTLINE);
            r(-9.0, 1.0, 18.0, 4.0, 0xff5b95e6);
            r(-1.5, 6.0, 3.0, 5.0, 0xff9ca3af);
            r(-8.0, 11.0, 16.0, 2.0, 0xff4b5563);
        }
        _ => {
            r(-10.0, -11.0, 20.0, 23.0, OUTLINE);
            r(-9.0, -10.0, 18.0, 21.0, 0xffb7bfcc);
            for k in 0..3 {
                r(-7.0, -8.0 + k as f32 * 7.0, 14.0, 5.0, 0xff8d97a8);
                r(-2.0, -6.0 + k as f32 * 7.0, 4.0, 1.0, OUTLINE);
            }
        }
    }
}

/// A barra de vida dele, embaixo do placar, com o que ele vai fazer e quando.
pub(super) fn bar(c: &mut Canvas, war: &War, cam: &Cam, text: &mut impl TextRaster) {
    let Some(b) = &war.boss else { return };
    let s = cam.s;
    let small = (4 * s).max(11);
    let (left, right) = (3 * s, cam.mini().0 - 5 * s);
    let w = (right - left).min(170 * s);
    let x = ((c.w as i32 - w) / 2).min(right - w).max(left);
    let y = cam.top() + 3 * s;
    // (um fundo escuro, para ler em cima de qualquer mapa)
    c.fill(x - 2 * s, y - s, x + w + 2 * s, y + small + small / 4 + 6 * s, 0xb01b1730);
    let name = text.mask(b.kind.name(), small, w);
    c.blit_mask(x + 1, y + 1, &name, OUTLINE);
    c.blit_mask(x, y, &name, WHITE);
    let hp = text.mask(&format!("{} / {}", b.hp, b.full), small, w - name.w as i32);
    c.blit_mask(x + w - hp.w as i32 + 1, y + 1, &hp, OUTLINE);
    c.blit_mask(x + w - hp.w as i32, y, &hp, WHITE);
    let (y0, y1) = (y + small + small / 4, y + small + small / 4 + 4 * s);
    c.fill(x - 1, y0 - 1, x + w + 1, y1 + 1, PANEL_EDGE);
    c.fill(x, y0, x + w, y1, DARK);
    let full = w * b.hp / b.full.max(1);
    let angry = b.angry();
    let color = if angry && (war.now / 200).is_multiple_of(2) { ORANGE } else { RED };
    c.fill(x, y0, x + full, y1, color);
    c.fill(x, y0, x + full, y0 + s, mix(color, WHITE, 0.35));
    // daqui para baixo ele fica bravo
    let line = x + w * 35 / 100;
    c.fill(line, y0, line + (s / 2).max(1), y1, WHITE);
    if b.hp > 0 && !matches!(war.phase, Phase::Over { .. }) {
        let (line, color) = match b.act {
            Some((act, _)) => (format!("{}!", act.name()), YELLOW),
            None if war.turn.is_multiple_of(2) => (format!("{} no fim desta vez", b.plan.name()), if (war.now / 300).is_multiple_of(2) { YELLOW } else { ORANGE }),
            None => (format!("{} daqui a 2 vezes", b.plan.name()), WHITE),
        };
        outlined(c, text, &line, small, x + w / 2, y1 + 3 * s, color);
    }
}

/// Ele no minimapa, e onde marcou.
pub(super) fn mini(c: &mut Canvas, war: &War, at: impl Fn(f32, f32) -> (i32, i32)) {
    let Some(b) = war.foe() else { return };
    let (x, y) = b.heart();
    let (x, y) = at(x, y);
    c.fill(x - 4, y - 4, x + 4, y + 4, DARK);
    c.fill(x - 3, y - 3, x + 3, y + 3, RED);
    if b.act.is_none() && (war.now / 300).is_multiple_of(2) {
        for m in &b.marks {
            let (x, y) = at(m.0, m.1);
            c.fill(x - 2, y, x + 3, y + 1, RED);
            c.fill(x, y - 2, x + 1, y + 3, RED);
        }
    }
}

/// Para onde a câmera olha enquanto ele faz a parte dele.
pub(super) fn focus(b: &Boss) -> Option<(f32, f32)> {
    let (act, age) = b.act?;
    if act == Act::Bite {
        return Some(b.head());
    }
    if act == Act::Dive && age > 500 {
        return b.marks.first().copied();
    }
    if act == Act::Swipe && age > 500 {
        return b.paw();
    }
    // o que está mais perto de cair
    let falling = (0..b.marks.len()).filter_map(|i| b.thrown(i)).max_by(|a, b| a.1.total_cmp(&b.1));
    let landed = (0..b.marks.len()).rev().find(|&i| age >= b.lands(act, i)).map(|i| b.marks[i]);
    match act {
        Act::Venom | Act::Balloons | Act::Throw => falling.map(|f| f.0).or(landed),
        _ => None,
    }
    .or(Some(b.heart()))
}

/// Letra nenhuma: no retrato não tem ninguém para dizer o nome.
struct Mute;
impl TextRaster for Mute {
    fn mask(&mut self, _: &str, _: i32, _: i32) -> crate::canvas::Mask {
        crate::canvas::Mask { w: 0, h: 0, alpha: Vec::new() }
    }
}

/// O chefe sozinho no mapa dele, para o painel escolher.
pub(super) fn portrait(kind: Kind, w: usize, h: usize) -> Canvas {
    let mut war = War::with_boss(kind, crate::war::Level::Normal, 1, crate::war::Rules::default());
    war.fighters.iter_mut().for_each(|f| f.alive = false);
    (war.props, war.crates, war.effects) = Default::default();
    let Some((x, y)) = war.boss.as_mut().map(|b| {
        b.marks.clear();
        b.heart()
    }) else {
        return Canvas::new(w, h);
    };
    // o tanto dele que cabe na altura
    let tall = [104, 112, 128][kind.code()];
    let s = ((h as i32 + tall / 2) / tall).max(1);
    let mut cam = Cam::fit(war.map.size(), s, 4000, 4000);
    (cam.vw, cam.vh) = ((w as i32 + s - 1) / s, (h as i32 + s - 1) / s);
    let up = [-14.0, 0.0, 4.0][kind.code()];
    cam.place(x - cam.vw as f32 / 2.0, y - up - cam.vh as f32 / 2.0);
    let mut field = super::Field::new(&war, &cam);
    let mut whole = Canvas::new(1, 1);
    let side = super::Side::new(String::new(), HIDE[0], sprite::Kind::Clawd, sprite::Skin::None);
    let sides = [side.clone(), side];
    let info = super::Info { sides: &sides, me: 0, online: false, notice: None, focused: true, target: None, calm: true, volume: 0, menu: false, mouse: None, ask: None, replay: None, card: None };
    field.repaint(&war);
    field.stage(&mut whole, &war, &info, &cam, &mut Mute);
    let mut out = Canvas::new(w, h);
    let from = (super::TOP_BAR * s) as usize;
    for (y, row) in out.px.chunks_exact_mut(w).enumerate() {
        row.copy_from_slice(&whole.px[(from + y) * whole.w..][..w]);
    }
    out
}
