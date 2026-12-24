//! O gatinho: o mesmo tamanho do Clawd (20 × 16, pés no y 16) e as mesmas poses, com o corpo
//! de gato: cabeção com orelhas, focinho, bigodes, patinhas de meia e um rabo que mexe conforme
//! o que ele está fazendo (abanando, de pé feliz, eriçado de susto, enrolado dormindo…).
//! Olhando para a direita; `Painter.flip` espelha.

use super::{clipboard, book, held, lin, ph, st, Painter, Pose, EYE};
use crate::behavior::Action::{self, *};

const PINK: u32 = 0xfff4a3b4;
const MOUTH: u32 = 0xff5a1f2b;
const WHISKER: u32 = 0xffeae4da;

/// Mistura duas cores (0 = só `a`, 1 = só `b`).
fn mix(a: u32, b: u32, k: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * k).round() as u32) << s
    };
    0xff00_0000 | ch(16) | ch(8) | ch(0)
}

/// Como está o rabo.
#[derive(Clone, Copy)]
enum Tail {
    /// Em pé atrás dele: altura, inclinação (-1 para trás … 1 para a frente) e ponta enrolada.
    Up { h: u8, lean: f32, curl: bool },
    /// Eriçado de susto: grosso e retinho.
    Puff,
    /// Caído no chão, atrás; `wrap`: enrolado na frente das patinhas (dormindo).
    Down { wrap: bool },
    /// Esticado para trás (correndo, girando).
    Back { wave: f32 },
    /// Pendurado (seguro pelo cangote).
    Hang { swing: f32 },
    /// Esparramado no chão (nocaute).
    Flat,
}

/// Orelhas: em pé, abaixadas (susto, briga feia) ou uma delas mexendo.
#[derive(Clone, Copy, PartialEq)]
enum Ears {
    Up,
    Flat,
    /// Uma orelha dá uma tremidinha (a de trás).
    Twitch,
}

fn tail_for(action: Action, t: u64) -> Tail {
    let sway = |period: u64, amp: f32| (ph(t, period, 0) * std::f32::consts::TAU).sin() * amp;
    match action {
        Idle | Yawn | Look => Tail::Up { h: 4, lean: sway(2600, 0.9), curl: ph(t, 5200, 0) > 0.6 },
        Walk => Tail::Up { h: 4, lean: sway(720, 0.7), curl: false },
        Inspect | Telescope | Computer | Coffee | Checklist | Coin | Water | Juggle | Balloon | Workout => {
            Tail::Up { h: 4, lean: sway(3000, 0.6), curl: true }
        }
        Read | Meditate => Tail::Down { wrap: false },
        Sleep => Tail::Down { wrap: true },
        Jump | Leap | Fall => Tail::Up { h: 5, lean: -1.0, curl: false },
        Land => Tail::Up { h: 3, lean: -0.5, curl: false },
        Celebrate | Pet | Wave | Ride | Vault => Tail::Up { h: 5, lean: sway(420, 0.5), curl: true },
        Dance => Tail::Up { h: 4, lean: st(ph(t, 800, 0), &[(0.0, -1.0), (0.5, 1.0)]), curl: true },
        Dangle => Tail::Hang { swing: (t as f32 / 1800.0 * std::f32::consts::TAU).sin() },
        Ouch | Hurt | Flee | Duck => Tail::Puff,
        Run | Spin | Dash | Sweep | Uppercut => Tail::Back { wave: sway(300, 1.0) },
        Ko | Floored => Tail::Flat,
        Dizzy => Tail::Up { h: 4, lean: sway(800, 1.0), curl: false },
        Eat | Hiccup => Tail::Up { h: 4, lean: sway(900, 0.6), curl: true },
        Sulk => Tail::Down { wrap: false },
        Hungry => Tail::Up { h: 3, lean: sway(2000, 0.4), curl: false },
        Sneeze => Tail::Up { h: 4, lean: -0.5, curl: false },
        Trip => Tail::Flat,
        Popcorn | Sit => Tail::Down { wrap: false },
        Peek => Tail::Up { h: 4, lean: sway(1800, 0.8), curl: true },
        Climb => Tail::Hang { swing: sway(900, 0.6) },
        Hang => Tail::Hang { swing: (t as f32 / 1400.0 * std::f32::consts::TAU).sin() },
        Lunge | Meteor | Charge => Tail::Back { wave: sway(220, 1.0) },
        Pounce => Tail::Up { h: 3, lean: sway(160, 1.0), curl: false },
        ChaseTail => Tail::Back { wave: sway(200, 1.0) },
        Tug => Tail::Back { wave: sway(180, 0.4) },
        Gift | Hug => Tail::Up { h: 5, lean: sway(420, 0.5), curl: true },
        Count => Tail::Up { h: 3, lean: sway(1600, 0.5), curl: false },
        Build => Tail::Up { h: 4, lean: sway(900, 0.6), curl: true },
        // briga e brincadeira: rabo em pé, a ponta chicoteando
        Guard | Punch | Kick | Laser | Block | Taunt | Grab | Throw | Carry | Rock | Paper | Scissors | Crouch | LowBlock | LowPunch
        | LowKick | Fireball | Super | Claws | Hook | Barrel | Quake | Axe | Jet | Star => {
            Tail::Up { h: 4, lean: sway(380, 0.8), curl: false }
        }
    }
}

fn ears_for(action: Action, t: u64) -> Ears {
    match action {
        Ouch | Hurt | Flee | Duck | Ko | Block | Dizzy | Laser | Dash | LowBlock | Floored | Fireball | Sulk | Trip | Lunge | Claws | Meteor => Ears::Flat,
        Idle | Look | Read | Computer | Coffee | Walk if ph(t, 3700, 0) > 0.95 => Ears::Twitch,
        _ => Ears::Up,
    }
}

/// O corpo do gatinho (dentro do quadro do corpo inteiro, como o do Clawd).
pub(super) fn body(pt: &mut Painter, p: &Pose, action: Action, t: u64, fur: u32) {
    let dark = mix(fur, 0xff000000, 0.28);
    let light = mix(fur, 0xfffff6ea, 0.62);
    let tail = tail_for(action, t);

    // o rabo em pé acompanha o tronco; caído, fica no chão
    let grounded = matches!(tail, Tail::Down { .. } | Tail::Flat | Tail::Hang { .. });
    pt.push(p.torso.0, if grounded { 0.0 } else { p.torso.1 });
    draw_tail(pt, tail, fur, dark);
    pt.pop();

    // patinhas (de meia clarinha)
    pt.push(0.0, p.leg_a);
    pt.rect(6.0, 13.0, 2.0, 3.0, fur);
    pt.rect(6.0, 15.0, 2.0, 1.0, light);
    pt.pop();
    pt.push(0.0, p.leg_b);
    if p.kick > 0.0 {
        pt.rect(13.0, 12.0, 2.0 + p.kick, 2.0, fur);
        pt.rect(14.0 + p.kick, 12.0, 1.0, 2.0, light);
    } else {
        pt.rect(12.0, 13.0, 2.0, 3.0, fur);
        pt.rect(12.0, 15.0, 2.0, 1.0, light);
    }
    pt.pop();

    pt.push(p.torso.0, p.torso.1);
    // corpinho, barriga e listras
    pt.rect(5.0, 9.0, 10.0, 4.0, fur);
    pt.rect(8.0, 10.0, 4.0, 3.0, light);
    pt.rect(5.0, 10.0, 1.0, 2.0, dark);
    pt.rect(14.0, 10.0, 1.0, 2.0, dark);

    // cabeção com bochechas
    let ears = ears_for(action, t);
    draw_ears(pt, ears, fur);
    pt.rect(4.0, 3.0, 12.0, 6.0, fur);
    pt.rect(3.0, 5.0, 14.0, 3.0, fur);
    // listras da testa
    pt.rect(7.0, 3.0, 1.0, 1.0, dark);
    pt.rect(9.0, 3.0, 2.0, 1.0, dark);
    pt.rect(12.0, 3.0, 1.0, 1.0, dark);
    if action == Workout {
        // faixinha na testa
        pt.rect(4.0, 3.0, 12.0, 1.0, 0xffef4444);
    }

    let (ex, ey) = p.eyes;
    // o focinho vira junto com o olhar (meio pixel inteiro por vez)
    let fx = ex.round().clamp(-1.0, 1.0);
    pt.rect(8.0 + fx, 7.0, 4.0, 2.0, light);
    pt.rect(9.0 + fx, 7.0, 2.0, 1.0, PINK);
    // bigodes
    for y in [6.8, 7.9] {
        pt.rect(1.0, y, 2.5, 0.34, WHISKER);
        pt.rect(16.5, y, 2.5, 0.34, WHISKER);
    }

    let eh = 2.0 * p.eye_sy;
    if p.ko {
        for x in [6.0, 13.0] {
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 2.0), (1.0, 2.0)] {
                pt.rect(x + dx, 4.5 + dy, 1.0, 1.0, EYE);
            }
        }
    } else {
        pt.rect(6.0 + ex, 5.0 + ey + (2.0 - eh), 1.0, eh, p.eye_color);
        pt.rect(13.0 + ex, 5.0 + ey + (2.0 - eh), 1.0, eh, p.eye_color);
    }
    if p.brows {
        pt.rect(5.0 + ex, 4.0, 2.0, 0.6, EYE);
        pt.rect(12.0 + ex, 4.0, 2.0, 0.6, EYE);
    }
    if let Some(m) = p.mouth {
        pt.rect(9.0 + fx, 8.0, 2.0, m.max(0.6), MOUTH);
        if m >= 1.5 {
            pt.rect(9.0 + fx, 8.0 + m - 0.7, 2.0, 0.7, PINK);
        }
    }
    super::wear_head(pt, t, 3.0);
    if pt.tie {
        super::wear_tie(pt, 9.0);
    }
    if action == Read {
        book(pt, t);
    }

    // patinhas da frente (as "mãos"); os objetos ficam onde fica a mão do Clawd.
    // Braço lá no alto (acima da cabeça do Clawd): o gatinho é mais alto, sobe mais um pouco.
    let lift = |(x, y): (f32, f32)| if y <= -4.0 { (x, y - 3.0) } else { (x, y) };
    let (arm_l, arm_r) = (lift(p.arm_l), lift(p.arm_r));
    pt.push(arm_l.0, arm_l.1);
    pt.rect(3.0, 10.0, 2.0, 2.0, fur);
    pt.rect(3.0, 11.0, 1.0, 1.0, light);
    pt.pop();
    pt.push(-1.0, 1.0);
    pt.push(p.tool.0, p.tool.1);
    held(pt, action, t);
    pt.pop();
    pt.pop();
    pt.push(arm_r.0, arm_r.1);
    let w = if p.long_arm { 3.0 } else { 2.0 } + p.reach;
    pt.rect(15.0, 10.0, w, 2.0, fur);
    pt.rect(14.0 + w, 11.0, 1.0, 1.0, light);
    pt.pop();
    if action == Checklist {
        pt.push(-1.0, 1.0);
        clipboard(pt, t);
        pt.pop();
    }
    pt.pop(); // tronco

    if let Tail::Down { wrap: true } = tail {
        // dormindo: o rabo enrolado na frente das patinhas
        pt.rect(3.0, 15.0, 12.0, 1.0, fur);
        pt.rect(14.0, 14.0, 2.0, 2.0, fur);
        pt.rect(15.0, 14.0, 1.0, 1.0, dark);
        for x in [5.0, 8.0, 11.0] {
            pt.rect(x, 15.0, 1.0, 1.0, dark);
        }
    }
    if action == Pet {
        purr(pt, t);
    }
}

fn draw_ears(pt: &mut Painter, ears: Ears, fur: u32) {
    // (desce, vai para fora) de cada orelha
    let (left, right) = match ears {
        Ears::Up => ((0.0, 0.0), (0.0, 0.0)),
        Ears::Flat => ((1.5, 1.0), (1.5, 1.0)),
        Ears::Twitch => ((1.0, 0.5), (0.0, 0.0)),
    };
    for (side, (down, out)) in [(-1.0f32, left), (1.0, right)] {
        // orelha esquerda nas colunas 4..7; a direita é o espelho (13..16)
        let x = |c: f32, w: f32| if side < 0.0 { c - out } else { 20.0 - c - w + out };
        pt.rect(x(4.0, 3.0), 2.0 + down, 3.0, 1.0, fur);
        pt.rect(x(4.0, 2.0), 1.0 + down, 2.0, 1.0, fur);
        pt.rect(x(4.0, 1.0), down, 1.0, 1.0, fur);
        pt.rect(x(5.0, 1.0), 2.0 + down, 1.0, 1.0, PINK);
    }
}

fn draw_tail(pt: &mut Painter, tail: Tail, fur: u32, dark: u32) {
    match tail {
        Tail::Up { h, lean, curl } => {
            // sai de trás do corpinho, vai para trás e sobe
            pt.rect(1.0, 12.0, 4.0, 1.0, fur);
            let h = h as usize + 1;
            let mut top = (0.0, 12.0);
            for i in 0..h {
                let k = (i + 1) as f32 / h as f32;
                let x = (lean * 1.6 * k * k).round();
                let y = 11.0 - i as f32;
                pt.rect(x, y, 1.0, 1.0, if i % 2 == 1 { dark } else { fur });
                top = (x, y);
            }
            // ponta escura, enrolada para a frente (ponto de interrogação) ou para cima
            if curl {
                pt.rect(top.0 + 1.0, top.1 - 1.0, 1.0, 1.0, dark);
            } else {
                pt.rect(top.0, top.1 - 1.0, 1.0, 1.0, dark);
            }
        }
        Tail::Puff => {
            pt.rect(1.0, 11.0, 4.0, 2.0, fur);
            pt.rect(-1.0, 4.0, 2.0, 9.0, fur);
            for y in [5.0, 7.0, 9.0] {
                pt.rect(-1.0, y, 2.0, 1.0, dark);
            }
            // pelinhos arrepiados
            pt.rect(-2.0, 5.0, 1.0, 1.0, fur);
            pt.rect(1.0, 6.0, 1.0, 1.0, fur);
            pt.rect(-2.0, 8.0, 1.0, 1.0, fur);
            pt.rect(1.0, 9.0, 1.0, 1.0, fur);
            pt.rect(-1.0, 3.0, 1.0, 1.0, dark);
        }
        Tail::Down { wrap } => {
            if wrap {
                // enrolado: só a base aparece atrás
                pt.rect(3.0, 12.0, 2.0, 1.0, fur);
                pt.rect(3.0, 13.0, 1.0, 2.0, fur);
            } else {
                pt.rect(1.0, 12.0, 4.0, 1.0, fur);
                pt.rect(0.0, 13.0, 1.0, 2.0, fur);
                pt.rect(-1.0, 15.0, 2.0, 1.0, dark);
                pt.rect(2.0, 12.0, 1.0, 1.0, dark);
            }
        }
        Tail::Back { wave } => {
            for i in 0..6 {
                let x = 4.0 - i as f32;
                let y = 11.0 - (i as f32 * 0.25).floor() + if i >= 3 { wave.round() } else { 0.0 };
                pt.rect(x, y, 1.0, 1.0, if i % 2 == 1 { dark } else { fur });
            }
            pt.rect(-2.0, 10.0 + wave.round(), 1.0, 1.0, dark);
        }
        Tail::Hang { swing } => {
            for i in 0..3 {
                let k = (i + 1) as f32 / 3.0;
                pt.rect(4.0 - (swing * 1.5 * k).round(), 12.0 + i as f32, 1.0, 1.0, if i % 2 == 1 { dark } else { fur });
            }
            pt.rect(4.0 - (swing * 1.5).round(), 15.0, 1.0, 1.0, dark);
        }
        Tail::Flat => {
            pt.rect(-3.0, 14.0, 8.0, 1.0, fur);
            for x in [-2.0, 0.0, 2.0] {
                pt.rect(x, 14.0, 1.0, 1.0, dark);
            }
        }
    }
}

/// Ronronando: risquinhos tremendo dos dois lados.
fn purr(pt: &mut Painter, t: u64) {
    let a = lin(((t as f32) / 1600.0).min(1.0), &[(0.0, 0.0), (0.15, 0.9), (0.8, 0.9), (1.0, 0.0)]);
    let j = st(ph(t, 160, 0), &[(0.0, 0.0), (0.5, 1.0)]);
    for (x, y) in [(-1.0 - j, 8.0), (-2.0 + j, 10.0), (20.0 + j, 8.0), (21.0 - j, 10.0)] {
        pt.rect_alpha(x, y, 1.0, 1.0, 0xfffde68a, a);
    }
}
